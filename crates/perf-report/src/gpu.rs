//! The graphics card a report was measured on, and what it can do (Paul's
//! hardware report, initiative PI-9): plain data, filled from wgpu by
//! `axcenity_render::gpu_report` so this crate needs no GPU code.

use serde::{Deserialize, Serialize};

/// A graphics card and its driver, as wgpu sees them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gpu {
    /// The card's name, e.g. "AMD Radeon RX 9070 XT (RADV GFX1201)".
    pub name: String,
    /// PCI vendor and device IDs (0 where the backend has none).
    pub vendor_id: u32,
    pub device_id: u32,
    /// "discrete", "integrated", "virtual", "software" or "other".
    pub kind: String,
    /// The graphics API: "Vulkan", "Dx12", "Metal" or "Gl".
    pub backend: String,
    /// The driver's name and version, as far as the backend says.
    pub driver: String,
    pub driver_info: String,
    /// The card's own memory in bytes, where it could be read.
    #[serde(default)]
    pub video_memory_bytes: Option<u64>,
    /// The texture budget the engine gives this card's memory
    /// (`render_types::texture_budget_for`), in bytes.
    #[serde(default)]
    pub texture_budget_bytes: Option<u64>,
    /// Every optional wgpu feature the card offers, by wgpu's name (e.g.
    /// `TEXTURE_COMPRESSION_BC`, `TIMESTAMP_QUERY`,
    /// `MULTI_DRAW_INDIRECT_COUNT`, `EXPERIMENTAL_RAY_QUERY`).
    #[serde(default)]
    pub features: Vec<String>,
    /// The limits that size the engine's work.
    #[serde(default)]
    pub limits: Vec<Limit>,
    /// The resolution scalers this build can use on this card.
    #[serde(default)]
    pub upscalers: Vec<String>,
}

/// One device limit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    pub name: String,
    pub value: u64,
}

/// A family of capabilities, for the readable summary.
pub struct Family {
    pub name: &'static str,
    /// Feature names, or the start of them, that belong to it.
    pub features: &'static [&'static str],
}

/// How [`Gpu::summary`] groups the features Paul's hardware report asks
/// for.
pub const FAMILIES: &[Family] = &[
    Family {
        name: "Texture formats",
        features: &[
            "TEXTURE_COMPRESSION_",
            "TEXTURE_FORMAT_",
            "FLOAT32_FILTERABLE",
            "RG11B10UFLOAT_RENDERABLE",
            "BGRA8UNORM_STORAGE",
        ],
    },
    Family {
        name: "Shader features",
        features: &[
            "SHADER_",
            "SUBGROUP",
            "EXPERIMENTAL_RAY_QUERY",
            "EXPERIMENTAL_MESH_SHADER",
            "DUAL_SOURCE_BLENDING",
        ],
    },
    Family {
        name: "Indirect drawing",
        features: &["INDIRECT_FIRST_INSTANCE", "MULTI_DRAW_INDIRECT"],
    },
    Family {
        name: "Descriptor indexing",
        features: &[
            "TEXTURE_BINDING_ARRAY",
            "BUFFER_BINDING_ARRAY",
            "STORAGE_RESOURCE_BINDING_ARRAY",
            "SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING",
            "STORAGE_TEXTURE_ARRAY_NON_UNIFORM_INDEXING",
            "UNIFORM_BUFFER_BINDING_ARRAYS",
            "PARTIALLY_BOUND_BINDING_ARRAY",
        ],
    },
    Family {
        name: "Timing and caching",
        features: &[
            "TIMESTAMP_QUERY",
            "PIPELINE_STATISTICS_QUERY",
            "PIPELINE_CACHE",
        ],
    },
];

impl Gpu {
    /// The card's features in `family`.
    pub fn features_in(&self, family: &Family) -> Vec<&str> {
        self.features
            .iter()
            .map(String::as_str)
            // A name matches its own variants too (`TIMESTAMP_QUERY` takes
            // `TIMESTAMP_QUERY_INSIDE_PASSES`).
            .filter(|feature| {
                family
                    .features
                    .iter()
                    .any(|wanted| feature.starts_with(wanted))
            })
            .collect()
    }

    /// A limit by name.
    pub fn limit(&self, name: &str) -> Option<u64> {
        self.limits
            .iter()
            .find(|limit| limit.name == name)
            .map(|limit| limit.value)
    }

    /// The card as Markdown lines (no heading).
    pub fn markdown(&self) -> String {
        let mut out = format!(
            "- GPU: {} ({}, {}; vendor {:#06x}, device {:#06x})\n- Driver: {} {}\n",
            self.name,
            self.kind,
            self.backend,
            self.vendor_id,
            self.device_id,
            self.driver,
            self.driver_info
        );
        if let Some(bytes) = self.video_memory_bytes {
            out.push_str(&format!("- Video memory: {}\n", gib(bytes)));
        }
        if let Some(bytes) = self.texture_budget_bytes {
            out.push_str(&format!("- Texture budget: {}\n", gib(bytes)));
        }
        if !self.upscalers.is_empty() {
            out.push_str(&format!(
                "- Resolution scaling: {}\n",
                self.upscalers.join(", ")
            ));
        }
        for family in FAMILIES {
            let features = self.features_in(family);
            out.push_str(&format!(
                "- {}: {}\n",
                family.name,
                if features.is_empty() {
                    "none".to_owned()
                } else {
                    features.join(", ")
                }
            ));
        }
        if !self.limits.is_empty() {
            let limits: Vec<String> = self
                .limits
                .iter()
                .map(|limit| format!("{} {}", limit.name, limit.value))
                .collect();
            out.push_str(&format!("- Limits: {}\n", limits.join(", ")));
        }
        out
    }
}

/// Bytes as GiB with one decimal.
pub(crate) fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / (1u64 << 30) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_are_grouped_by_family() {
        let gpu = Gpu {
            features: vec![
                "TEXTURE_COMPRESSION_BC".into(),
                "MULTI_DRAW_INDIRECT_COUNT".into(),
                "TIMESTAMP_QUERY".into(),
                "TIMESTAMP_QUERY_INSIDE_PASSES".into(),
                "SHADER_F16".into(),
            ],
            limits: vec![Limit {
                name: "max_texture_dimension_2d".into(),
                value: 16384,
            }],
            ..Gpu::default()
        };
        assert_eq!(gpu.features_in(&FAMILIES[0]), ["TEXTURE_COMPRESSION_BC"]);
        assert_eq!(gpu.features_in(&FAMILIES[2]), ["MULTI_DRAW_INDIRECT_COUNT"]);
        assert_eq!(
            gpu.features_in(&FAMILIES[4]),
            ["TIMESTAMP_QUERY", "TIMESTAMP_QUERY_INSIDE_PASSES"]
        );
        assert_eq!(gpu.limit("max_texture_dimension_2d"), Some(16384));
        let text = gpu.markdown();
        assert!(text.contains("- Descriptor indexing: none"), "{text}");
        assert!(text.contains("- Shader features: SHADER_F16"), "{text}");
    }
}
