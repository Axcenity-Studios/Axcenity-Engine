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
         "direction": "how to say it", "seed": 7, "out": "line.wav"}
        -> {"id": 1, "ok": true, "seconds": 3.2, "took": 4.1}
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


class Models:
    """Keeps the model last used loaded; loading another frees it first."""

    def __init__(self):
        self.dir = None
        self.model = None

    def get(self, model_dir):
        if self.dir == model_dir:
            return self.model
        import torch
        stand_in_for_torchaudio()
        from qwen_tts import Qwen3TTSModel
        self.model = None
        if device() == 'cuda':
            torch.cuda.empty_cache()
        where = device()
        dtype = torch.float32 if where == 'cpu' else torch.bfloat16
        print(f'loading {os.path.basename(model_dir)} on {where}', file=sys.stderr, flush=True)
        self.model = Qwen3TTSModel.from_pretrained(
            model_dir, device_map=where, dtype=dtype, attn_implementation='sdpa')
        self.dir = model_dir
        return self.model


def say(models, request):
    import soundfile
    import torch
    model = models.get(request['model_dir'])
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
    return {'seconds': round(len(audio) / rate, 3), 'took': round(time.time() - start, 3)}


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
