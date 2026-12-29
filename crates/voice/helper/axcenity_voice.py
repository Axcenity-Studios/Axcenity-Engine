"""Axcenity's voice helper: speaks lines with Qwen3-TTS for the editor.

The editor installs this file with the voice add-on (Settings > Voices) and runs
it with the add-on's own Python. It never runs inside a game.

    python axcenity_voice.py check
        Prints one JSON line: {"torch": ..., "device": ...}.
    python axcenity_voice.py serve
        Reads one JSON request per line on stdin and answers each with one JSON
        line on stdout:
        {"id": 1, "model_dir": "...", "kind": "described" | "preset",
         "text": "...", "voice": "a description" | "a speaker",
         "direction": "how to say it", "seed": 7, "out": "line.wav",
         "on_processor": false, "card_share": 0.75}
        -> {"id": 1, "ok": true, "seconds": 3.2, "took": 4.1, "paused": 0.9,
            "device": "cuda"}
        `on_processor` makes the line on the CPU even with a graphics card;
        `card_share` below 1 has the card wait between steps for the rest
        of the time, so the desktop, drawn on the same card, keeps its
        frames.
        or {"id": 1, "ok": false, "error": "..."}
        Lines starting with anything else are progress notes for people.

Licence: Apache-2.0, like the engine. Qwen3-TTS is Apache-2.0 (Alibaba's Qwen team).
"""
import json
import os
import sys
import time


def device():
    import torch
    if torch.cuda.is_available():
        return 'cuda'
    if getattr(torch.backends, 'mps', None) and torch.backends.mps.is_available():
        return 'mps'
    return 'cpu'


def describe_device():
    import torch
    where = device()
    name = where
    if where == 'cuda':
        name = torch.cuda.get_device_name(0)
        if getattr(torch.version, 'hip', None):
            name += ' (ROCm)'
    return {'torch': torch.__version__, 'device': where, 'name': name}


def stand_in_for_torchaudio():
    """qwen-tts imports torchaudio for its 25 Hz tokenizer only, which the 12 Hz
    models never use; the add-on doesn't install torchaudio (its last release no
    longer matches new PyTorch), so a stand-in package beside this helper answers
    that import."""
    try:
        import torchaudio.compliance.kaldi  # noqa: F401
        return
    except Exception:
        pass
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'stand-ins')
    kaldi = os.path.join(root, 'torchaudio', 'compliance')
    os.makedirs(kaldi, exist_ok=True)
    for path, text in [
        (os.path.join(root, 'torchaudio', '__init__.py'), ''),
        (os.path.join(kaldi, '__init__.py'), ''),
        (os.path.join(kaldi, 'kaldi.py'),
         'def fbank(*args, **kwargs):\n'
         '    raise RuntimeError("torchaudio is not installed: only the 25 Hz Qwen3 tokenizer needs it")\n'),
    ]:
        if not os.path.exists(path):
            with open(path, 'w') as file:
                file.write(text)
    for name in [name for name in sys.modules if name.split('.')[0] == 'torchaudio']:
        del sys.modules[name]
    sys.path.insert(0, root)


class Pace:
    """Lets the graphics card go between the model's steps.

    A line is hundreds of small steps, queued faster than the card runs
    them, so the card stays busy from the first to the last and the
    desktop's frames wait behind them. After each step this waits for the
    card to finish it, then pauses for the share of the time the voice
    doesn't take (a step of 12 ms and a share of 0.75: 4 ms)."""

    def __init__(self):
        self.share = 1.0
        self.last = None
        self.paused = 0.0

    def start(self, share):
        self.share = min(max(float(share), 0.1), 1.0)
        self.last = None
        self.paused = 0.0

    def __call__(self, *_):
        if self.share >= 1.0:
            return
        import torch
        torch.cuda.synchronize()
        now = time.perf_counter()
        if self.last is not None:
            rest = min((now - self.last) * (1.0 - self.share) / self.share, 0.05)
            time.sleep(rest)
            self.paused += rest
        self.last = time.perf_counter()


class Models:
    """Keeps the model last used loaded; loading another (or the same on
    another device) frees it first."""

    def __init__(self):
        self.dir = None
        self.where = None
        self.model = None
        self.pace = Pace()

    def get(self, model_dir, on_processor=False):
        where = 'cpu' if on_processor else device()
        if self.dir == model_dir and self.where == where:
            return self.model
        import torch
        stand_in_for_torchaudio()
        from qwen_tts import Qwen3TTSModel
        self.model = None
        if device() == 'cuda':
            torch.cuda.empty_cache()
        dtype = torch.float32 if where == 'cpu' else torch.bfloat16
        print(f'loading {os.path.basename(model_dir)} on {where}', file=sys.stderr, flush=True)
        self.model = Qwen3TTSModel.from_pretrained(
            model_dir, device_map=where, dtype=dtype, attn_implementation='sdpa')
        if where == 'cuda':
            # Each step of the talker and of its code predictor (15 a frame
            # of sound) ends in the pace.
            for module in self.model.model.modules():
                name = type(module).__name__
                if name.startswith('Qwen3TTSTalker') and name.endswith('ForConditionalGeneration'):
                    module.register_forward_hook(self.pace)
        self.dir = model_dir
        self.where = where
        return self.model


def say(models, request):
    import soundfile
    import torch
    model = models.get(request['model_dir'], bool(request.get('on_processor', False)))
    models.pace.start(request.get('card_share', 1.0) if models.where == 'cuda' else 1.0)
    torch.manual_seed(int(request.get('seed', 7)))
    start = time.time()
    text = request['text']
    direction = request.get('direction', '')
    if request['kind'] == 'described':
        voice = request.get('voice', '').strip().rstrip('.')
        instruct = f'{voice}, speaking {direction}' if voice else f'Speaking {direction}'
        wavs, rate = model.generate_voice_design(text=text, language='English', instruct=instruct)
    else:
        instruct = f'Speak {direction}' if direction else None
        wavs, rate = model.generate_custom_voice(
            text=text, language='English', speaker=request['voice'], instruct=instruct)
    audio = wavs[0]
    soundfile.write(request['out'], audio, rate)
    return {'seconds': round(len(audio) / rate, 3), 'took': round(time.time() - start, 3),
            'paused': round(models.pace.paused, 3), 'device': models.where}


def serve():
    # Libraries print notes of their own: they go to stderr, so stdout carries only answers.
    answers = sys.stdout
    sys.stdout = sys.stderr
    models = Models()
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        answer = {}
        try:
            request = json.loads(line)
            answer['id'] = request.get('id')
            answer.update(say(models, request))
            answer['ok'] = True
        except Exception as error:  # every failure goes back to the editor as text
            answer['ok'] = False
            answer['error'] = f'{type(error).__name__}: {error}'
        answers.write(json.dumps(answer) + '\n')
        answers.flush()


def main():
    command = sys.argv[1] if len(sys.argv) > 1 else ''
    if command == 'check':
        print(json.dumps(describe_device()), flush=True)
    elif command == 'serve':
        serve()
    else:
        print(__doc__, file=sys.stderr)
        sys.exit(2)


if __name__ == '__main__':
    main()
