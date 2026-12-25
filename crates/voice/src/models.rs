//! The three models the add-on can install, and every file each one
//! downloads from Hugging Face, pinned to a revision by size and SHA-256 so
//! an install can't pick up anything else.

use serde::{Deserialize, Serialize};

/// A model the add-on installs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    /// Qwen3-TTS VoiceDesign: a voice written in words.
    Described,
    /// Qwen3-TTS CustomVoice: nine preset speakers.
    Preset,
    /// ZONOS3-Mini: ten preset voices, mood dials, stress on single words.
    Zonos,
}

/// One file of a model's repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepoFile {
    pub path: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

impl Model {
    pub const ALL: [Model; 3] = [Model::Described, Model::Preset, Model::Zonos];

    /// The model whose [`id`](Model::id) is `id`.
    pub fn from_id(id: &str) -> Option<Model> {
        Model::ALL.into_iter().find(|model| model.id() == id)
    }

    /// Its folder name under the add-on's `models/`, and its name in a
    /// character's file.
    pub fn id(self) -> &'static str {
        match self {
            Model::Described => "qwen3-described",
            Model::Preset => "qwen3-preset",
            Model::Zonos => "zonos3",
        }
    }

    /// The Hugging Face repository it comes from.
    pub fn repo(self) -> &'static str {
        match self {
            Model::Described => "Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign",
            Model::Preset => "Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice",
            Model::Zonos => "Zyphra/ZONOS3-Mini",
        }
    }

    /// The repository's commit the files are pinned to.
    pub fn revision(self) -> &'static str {
        match self {
            Model::Described => "5ecdb67327fd37bb2e042aab12ff7391903235d3",
            Model::Preset => "0c0e3051f131929182e2c023b9537f8b1c68adfe",
            Model::Zonos => "8843977b1f3340c2bd8d7082692809ad5189e33c",
        }
    }

    pub fn files(self) -> &'static [RepoFile] {
        match self {
            Model::Described => QWEN_DESCRIBED_FILES,
            Model::Preset => QWEN_PRESET_FILES,
            Model::Zonos => ZONOS_FILES,
        }
    }

    /// Bytes its files take.
    pub fn download_size(self) -> u64 {
        self.files().iter().map(|file| file.size).sum()
    }

    /// Whether it runs in the add-on's Python (Qwen3), not its own server.
    pub fn uses_python_models(self) -> bool {
        matches!(self, Model::Described | Model::Preset)
    }

    /// The address of `file` at the pinned revision.
    pub fn url(self, file: &RepoFile) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo(),
            self.revision(),
            file.path
        )
    }
}

// Made from each repository's file list at the revision above (the
// `lfs.oid` of a large file, the SHA-256 of a small one's bytes).

// Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign: 11 files, 4.52 GB.
pub(crate) const QWEN_DESCRIBED_FILES: &[RepoFile] = &[
    RepoFile {
        path: "config.json",
        size: 4421,
        sha256: "aecd2cc4c1fe9edef1cb7ca7c401685a43879ad43f3f9e883f1c6760b61731e0",
    },
    RepoFile {
        path: "generation_config.json",
        size: 245,
        sha256: "f1b90b4513f3b34c62851049e2492d7b4c5940daf1276f89c82b8ef04127f3aa",
    },
    RepoFile {
        path: "merges.txt",
        size: 1671839,
        sha256: "599bab54075088774b1733fde865d5bd747cbcc7a547c5bc12610e874e26f5e3",
    },
    RepoFile {
        path: "model.safetensors",
        size: 3833402552,
        sha256: "391e8db219f292c515297cdceeb43e4eae67cdde35fa57e79a6a8a532fca0522",
    },
    RepoFile {
        path: "preprocessor_config.json",
        size: 127,
        sha256: "efdde1022ea9d76928bf7a9cd53139138f5ba2e466e837f08f6105ab1af1c119",
    },
    RepoFile {
        path: "speech_tokenizer/config.json",
        size: 2336,
        sha256: "ee65bb901c876664ab8707c487157aa1a6ee57c65969b28fb5ec9dc211e68167",
    },
    RepoFile {
        path: "speech_tokenizer/configuration.json",
        size: 76,
        sha256: "6bc26d64eb5024b4d1dab5a52371958b429256d6c9d59787f1f5294a54e0cebd",
    },
    RepoFile {
        path: "speech_tokenizer/model.safetensors",
        size: 682293092,
        sha256: "836b7b357f5ea43e889936a3709af68dfe3751881acefe4ecf0dbd30ba571258",
    },
    RepoFile {
        path: "speech_tokenizer/preprocessor_config.json",
        size: 234,
        sha256: "fcb3805e597e786d4067706e602f6688524640f8d3396790e2e09b5942fcbdfb",
    },
    RepoFile {
        path: "tokenizer_config.json",
        size: 7344,
        sha256: "dc3c31c3bdaedd5016382bb3cbe07323026775ad51f5a4fb564505992ae4a670",
    },
    RepoFile {
        path: "vocab.json",
        size: 2776833,
        sha256: "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910",
    },
];

// Qwen/Qwen3-TTS-12Hz-1.7B-CustomVoice: 11 files, 4.52 GB.
pub(crate) const QWEN_PRESET_FILES: &[RepoFile] = &[
    RepoFile {
        path: "config.json",
        size: 4908,
        sha256: "17a07f527a1c25ea30b4e023a184482a23d3e279d697b1dc81b1bde498d29cf9",
    },
    RepoFile {
        path: "generation_config.json",
        size: 245,
        sha256: "f1b90b4513f3b34c62851049e2492d7b4c5940daf1276f89c82b8ef04127f3aa",
    },
    RepoFile {
        path: "merges.txt",
        size: 1671839,
        sha256: "599bab54075088774b1733fde865d5bd747cbcc7a547c5bc12610e874e26f5e3",
    },
    RepoFile {
        path: "model.safetensors",
        size: 3833402552,
        sha256: "38b1d5971bdbd982b561cccec982669a53b0537c3cf5e9bd4778ed07bb2f5137",
    },
    RepoFile {
        path: "preprocessor_config.json",
        size: 127,
        sha256: "efdde1022ea9d76928bf7a9cd53139138f5ba2e466e837f08f6105ab1af1c119",
    },
    RepoFile {
        path: "speech_tokenizer/config.json",
        size: 2336,
        sha256: "ee65bb901c876664ab8707c487157aa1a6ee57c65969b28fb5ec9dc211e68167",
    },
    RepoFile {
        path: "speech_tokenizer/configuration.json",
        size: 76,
        sha256: "6bc26d64eb5024b4d1dab5a52371958b429256d6c9d59787f1f5294a54e0cebd",
    },
    RepoFile {
        path: "speech_tokenizer/model.safetensors",
        size: 682293092,
        sha256: "836b7b357f5ea43e889936a3709af68dfe3751881acefe4ecf0dbd30ba571258",
    },
    RepoFile {
        path: "speech_tokenizer/preprocessor_config.json",
        size: 234,
        sha256: "fcb3805e597e786d4067706e602f6688524640f8d3396790e2e09b5942fcbdfb",
    },
    RepoFile {
        path: "tokenizer_config.json",
        size: 7344,
        sha256: "dc3c31c3bdaedd5016382bb3cbe07323026775ad51f5a4fb564505992ae4a670",
    },
    RepoFile {
        path: "vocab.json",
        size: 2776833,
        sha256: "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910",
    },
];

// Zyphra/ZONOS3-Mini (the GGUF build and its English voices): 34 files, 1.17 GB.
pub(crate) const ZONOS_FILES: &[RepoFile] = &[
    RepoFile {
        path: "gguf/backbone-ptq.gguf",
        size: 663150624,
        sha256: "66fceb6d73a8c30bde80249e4112bb308380ab7f3384fa11c8e4048115e4ceec",
    },
    RepoFile {
        path: "gguf/spk-encoder.gguf",
        size: 45385728,
        sha256: "9539f340b70be246005403b9c254732e180e85e0b3c57fb1973f0d6bc6c59bdc",
    },
    RepoFile {
        path: "gguf/steer.gguf",
        size: 204960,
        sha256: "6e8e3f86e89a09801ce083b9286f43263ec696acfaff72e25aca537aa9efa90c",
    },
    RepoFile {
        path: "gguf/voices/English/Cillian_en-Irish_M_1.codes.npy",
        size: 5928,
        sha256: "dadae1124c63cda7a0627fd282d54aa255a8800155eae1b9da54b08b345c2f10",
    },
    RepoFile {
        path: "gguf/voices/English/Cillian_en-Irish_M_1.embedding.npy",
        size: 896,
        sha256: "f3125fae2f679fb5c8128d308ddd02986fd7d914975d17cc6dadf9eb130b1061",
    },
    RepoFile {
        path: "gguf/voices/English/Cillian_en-Irish_M_1.wav",
        size: 852644,
        sha256: "d43eda64c4928dfb30ecf547e4a00100b8f83ed0eb5c1e07116725794da72ea2",
    },
    RepoFile {
        path: "gguf/voices/English/Imogen_en-British_F_1.codes.npy",
        size: 7728,
        sha256: "c906f6c405c9078607fe9c54cf1b71ef0e112839490499e34bf8791ed1ad7e86",
    },
    RepoFile {
        path: "gguf/voices/English/Imogen_en-British_F_1.embedding.npy",
        size: 896,
        sha256: "683424b91faeade48c8a92e05e1c3679366abbba443ef62eccba8dc40de48e9e",
    },
    RepoFile {
        path: "gguf/voices/English/Imogen_en-British_F_1.wav",
        size: 1117244,
        sha256: "dde4691a6ccd95f4928fbbc4e2d49089824b264575bc0bf0ac4986dd2f8082c5",
    },
    RepoFile {
        path: "gguf/voices/English/Jett_en-energetic_M_1.codes.npy",
        size: 6608,
        sha256: "8f32e946509673ae422c37cc9b79957cb569f212360745f9110d343f6f1f9f2c",
    },
    RepoFile {
        path: "gguf/voices/English/Jett_en-energetic_M_1.embedding.npy",
        size: 896,
        sha256: "624b749d220dac7fdcda479b1964cb8f7de58c838c1357f2f0161dac06e34f48",
    },
    RepoFile {
        path: "gguf/voices/English/Jett_en-energetic_M_1.wav",
        size: 952604,
        sha256: "107c8350f191d47401da6844158528d0f493cbf46be4dee6bb81dd71bc052619",
    },
    RepoFile {
        path: "gguf/voices/English/Morgana_en-witch_F_1.codes.npy",
        size: 12448,
        sha256: "2f60227a9f7cdc6ce696548f4c28c199d3f5afeadf7317a1bde132575a1ed731",
    },
    RepoFile {
        path: "gguf/voices/English/Morgana_en-witch_F_1.embedding.npy",
        size: 896,
        sha256: "a817387697c43138639aa1e52a9e42d9f3a629655e0faea5ac8565eb8e57c091",
    },
    RepoFile {
        path: "gguf/voices/English/Morgana_en-witch_F_1.mp3",
        size: 329812,
        sha256: "8fec617ca7a4044f930c108ded0daf814ca93e61d97a7df626373aa182240ece",
    },
    RepoFile {
        path: "gguf/voices/English/Rupert_en-British_M_1.codes.npy",
        size: 8048,
        sha256: "abf42171c7402fea5888ec350a50b64fd78777e44d7caf665c04e4e2b629fc79",
    },
    RepoFile {
        path: "gguf/voices/English/Rupert_en-British_M_1.embedding.npy",
        size: 896,
        sha256: "0c68e699376dbafdc1ab0fadc133f48e7df9cb33b3a7b80b05f42c5c0aad8fa7",
    },
    RepoFile {
        path: "gguf/voices/English/Rupert_en-British_M_1.wav",
        size: 1164284,
        sha256: "3743b94cfc35c004fb5c2bcc9c2a537b605e3e15d4677e2b5b811bc18d95151e",
    },
    RepoFile {
        path: "gguf/voices/English/Sakura_en-anime_F_1.codes.npy",
        size: 9168,
        sha256: "4b8c8288b45e1a3ff5aa3adc05a4af386f5889e9ab47902ff36f9daa8900ded2",
    },
    RepoFile {
        path: "gguf/voices/English/Sakura_en-anime_F_1.embedding.npy",
        size: 896,
        sha256: "daf3e82d2e6f2ce2fe90c73473a312a721295ae7f85763f99c87ee2f861063a9",
    },
    RepoFile {
        path: "gguf/voices/English/Sakura_en-anime_F_1.wav",
        size: 1328924,
        sha256: "01e8f47241546efd1223bd1cac09ea81f1d9ae2cf3148260f37413f05db40229",
    },
    RepoFile {
        path: "gguf/voices/English/Savannah_en-American_F_1.codes.npy",
        size: 6968,
        sha256: "f6e450fea8fa521c6be32b64fc61f48d6f9fd8301fe5759abd2315ce6ac946fb",
    },
    RepoFile {
        path: "gguf/voices/English/Savannah_en-American_F_1.embedding.npy",
        size: 896,
        sha256: "dd81587e66f96fb62da47ef13d5d867de464ca386a83f01b4403cdd19629ca6c",
    },
    RepoFile {
        path: "gguf/voices/English/Savannah_en-American_F_1.mp3",
        size: 183527,
        sha256: "f8d5eaf8f6c18a0a3b452652da62d821f819d4e95f6347aa29986a503e219d14",
    },
    RepoFile {
        path: "gguf/voices/English/Thaddeus_en-announcervoice_M_1.codes.npy",
        size: 9368,
        sha256: "5c76de5bf16fd10282fced313c6c00a03fa2150b1df4c2382e19c6cbad65f179",
    },
    RepoFile {
        path: "gguf/voices/English/Thaddeus_en-announcervoice_M_1.embedding.npy",
        size: 896,
        sha256: "fc8e21356730988aa20da70123991404345e0bdbfe3afe31e6371d8d93095461",
    },
    RepoFile {
        path: "gguf/voices/English/Thaddeus_en-announcervoice_M_1.mp3",
        size: 247474,
        sha256: "c7fc96a18645b129b1e55659379ba796f5cfd70a800068b977d37f1254e93c52",
    },
    RepoFile {
        path: "gguf/voices/English/Willow_en-asrm_F_1.codes.npy",
        size: 15048,
        sha256: "29ca4c14c16bb09b2bc48bb93f2d5a56327558d64271e54ebd1f713a4204905b",
    },
    RepoFile {
        path: "gguf/voices/English/Willow_en-asrm_F_1.embedding.npy",
        size: 896,
        sha256: "6ebb84309f21f1dcbe6371e2355dc98f8ee3d0aee5850c305d06a73fe0a7c222",
    },
    RepoFile {
        path: "gguf/voices/English/Willow_en-asrm_F_1.wav",
        size: 2193284,
        sha256: "6a7574e4b91794390867027eb5c2c2a12f6cef557fc7d804b45f985144a50e5e",
    },
    RepoFile {
        path: "gguf/voices/English/Wyatt_en-American_M_1.codes.npy",
        size: 10248,
        sha256: "7a854f9b66eefa9203a9f752c2a1ec808345b4d72ac34f8547ee776c58e4b72f",
    },
    RepoFile {
        path: "gguf/voices/English/Wyatt_en-American_M_1.embedding.npy",
        size: 896,
        sha256: "b39d377b653ebaca6bbd4ecd13c382fe16d81f0cfae27217d9b626e5589a0511",
    },
    RepoFile {
        path: "gguf/voices/English/Wyatt_en-American_M_1.ogg",
        size: 147400,
        sha256: "92c17f6eff4c9612ece96f0efae6f74f8e6b381f8c851ce739cdf0854a5a5831",
    },
    RepoFile {
        path: "gguf/zac-keep2.gguf",
        size: 452325440,
        sha256: "834e5b70b88294afc3c702a478487e0664dcc6b574c16fc6167d72444aabeafd",
    },
];
