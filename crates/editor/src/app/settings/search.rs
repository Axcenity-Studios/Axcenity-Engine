//! The rows universal search can find in the Settings window, and how a
//! found row is scrolled to and outlined.

use super::*;
use axcenity_locale::{tr, tr_key};

/// A row of the Settings window that universal search lists
/// (`app/search.rs`): picking it opens its page, scrolls to the row and
/// outlines it for a moment ([`find_setting`]).
pub(in crate::app) struct SearchableSetting {
    pub page: SettingsPage,
    /// What the row says: the label, section or checkbox it's found by.
    pub name: &'static str,
    /// Other words for it.
    pub aliases: &'static [&'static str],
    pub description: &'static str,
}

pub(super) const fn setting(
    page: SettingsPage,
    name: &'static str,
    aliases: &'static [&'static str],
    description: &'static str,
) -> SearchableSetting {
    SearchableSetting {
        page,
        name,
        aliases,
        description,
    }
}

/// Every searchable row, by page. `every_searchable_setting_is_found_on_its_page`
/// checks each name is drawn (and highlighted) on its page.
pub(in crate::app) const SEARCHABLE: &[SearchableSetting] = {
    use SettingsPage::*;
    &[
        setting(
            Appearance,
            tr_key("Language"),
            &[
                "Translation",
                "Interface language",
                "Locale",
                "Display language",
            ],
            tr_key("The language the editor is shown in, or your computer's."),
        ),
        setting(
            Appearance,
            tr_key("Theme"),
            &[
                "Dark mode",
                "Light mode",
                "Match system",
                "Colors",
                "Dracula",
                "Gruvbox",
                "Nord",
                "Catppuccin",
                "Tokyo Night",
                "One Dark",
                "Solarized",
                "Rose Pine",
            ],
            tr_key("Dark, light, System, or a curated preset theme."),
        ),
        setting(
            Appearance,
            tr_key("Accent"),
            &["Accent color", "Highlight color", "Selection color"],
            tr_key("The color of selections, focus rings and primary buttons."),
        ),
        setting(
            Appearance,
            tr_key("Interface scale"),
            &["Zoom", "UI size", "DPI", "Bigger text"],
            tr_key("How big the whole editor is drawn, 90% to 150%."),
        ),
        setting(
            Appearance,
            tr_key("Ribbon"),
            &[
                "Center ribbon",
                "Ribbon alignment",
                "Toolbar position",
                "Centered buttons",
            ],
            tr_key(
                "Whether the ribbon's buttons start at the left of the window or sit in its middle.",
            ),
        ),
        setting(
            Typography,
            tr_key("Density"),
            &["Compact", "Comfortable", "Spacing", "Row height"],
            tr_key("How much room rows and controls get."),
        ),
        setting(
            Typography,
            tr_key("Code and Output"),
            &[
                "Code font",
                "Code font size",
                "Console font",
                "Monospace",
                "Monospace font",
                "Script text size",
            ],
            tr_key("The typeface and size of code in scripts and the Console."),
        ),
        setting(
            Typography,
            tr_key("Interface font"),
            &["Font", "Typeface", "Import font", "Custom font", "UI font"],
            tr_key("Pick a built-in interface font or import your own .ttf/.otf file."),
        ),
        setting(
            Layout,
            tr_key("Layouts"),
            &[
                "Layout presets",
                "Workspaces",
                "Save layout",
                "Scripting layout",
                "Animation layout",
                "Modeling layout",
                "Reset layout",
                "Panels",
                "Docking",
            ],
            tr_key(
                "Switch to a preset for a task or a layout you saved, save this one, or reset it.",
            ),
        ),
        setting(
            Layout,
            tr_key("Show the status bar"),
            &[
                "Status bar",
                "Status strip",
                "Footer",
                "Error count",
                "Bottom bar",
            ],
            tr_key(
                "A strip along the bottom with the newest message, the error and warning \
             counts, background work and the selection.",
            ),
        ),
        setting(
            Layout,
            tr_key("Start screen navigation"),
            &[
                "Sidebar",
                "Top bar",
                "Navigation",
                "Home screen",
                "Collapse sidebar",
            ],
            tr_key("The start screen's pages down the left side, or as tabs across the top."),
        ),
        setting(
            Layout,
            tr_key("Fold the sidebar to its icons"),
            &["Collapse sidebar", "Compact sidebar", "Icons only"],
            tr_key("The start screen's sidebar shows only its icons, each with a tooltip."),
        ),
        setting(
            Saving,
            tr_key("Keep a copy of unsaved work"),
            &[
                "AutoRecover",
                "Autosave",
                "Auto save",
                "Crash recovery",
                "Power outage",
            ],
            tr_key("How often unsaved work is copied, so a crash or power cut doesn't lose it."),
        ),
        setting(
            Saving,
            tr_key("Undo memory"),
            &["Undo limit", "Undo steps", "History size", "Memory"],
            tr_key("The most memory undo keeps before its oldest steps go."),
        ),
        setting(
            Tools,
            tr_key("Blender"),
            &[
                "Edit in Blender",
                "Blender path",
                "External editor",
                "3D modeling program",
            ],
            tr_key("The Blender program Edit in Blender opens models in."),
        ),
        setting(
            Libraries,
            tr_key("Add a library"),
            &[
                "Asset library",
                "Git assets",
                "GitHub assets",
                "Download assets from GitHub",
                "Shared assets",
                "Building pieces",
            ],
            tr_key("Download a Git repository of models and prefabs for every project."),
        ),
        setting(
            Voices,
            tr_key("Voice models"),
            &[
                "Text to speech",
                "TTS",
                "Speech",
                "Voice lines",
                "Qwen3",
                "ZONOS3",
                "Install voices",
            ],
            tr_key("Install voices that say characters' lines out loud."),
        ),
        setting(
            Libraries,
            tr_key("Your libraries"),
            &["Update library", "Remove library", "Update assets"],
            tr_key("The asset libraries you added: update or remove them."),
        ),
        setting(
            Tools,
            tr_key("Steamworks SDK"),
            &["Steam", "steam_api", "Steam library", "Steamworks"],
            tr_key("Your Steamworks SDK folder: Build Game copies Valve's Steam library from it."),
        ),
        setting(
            Tools,
            tr_key("Luau language server"),
            &[
                "luau-lsp",
                "Type checking",
                "Script errors",
                "Download language server",
                "Diagnostics",
            ],
            tr_key("Underlines type errors and lints in script tabs. Packages include it."),
        ),
        setting(
            Viewport,
            tr_key("Show every light's cone"),
            &["Light cones", "Spotlight"],
            tr_key("Off, only the selected light shows where it shines."),
        ),
        setting(
            Viewport,
            tr_key("Show the game's UI while editing"),
            &["HUD", "Game UI", "Screens", "Hide UI"],
            tr_key("Off, the game's HUD and menus show only in Play or while one is selected."),
        ),
        setting(
            Viewport,
            tr_key("Show the measuring grid"),
            &["Grid", "Ruler", "Units"],
            tr_key("Lines and distances in units on the ground plate, while editing."),
        ),
        setting(
            Viewport,
            tr_key("Grid strength"),
            &["Grid opacity", "Grid lines"],
            tr_key("How solid the grid's lines are."),
        ),
        setting(
            Viewport,
            tr_key("Show the view cube"),
            &["View cube", "Navigation cube", "Gizmo"],
            tr_key("The cube in the viewport's corner that turns the camera to a face."),
        ),
        setting(
            Viewport,
            tr_key("Show the viewport bar"),
            &[
                "Viewport bar",
                "Camera speed",
                "FPS",
                "Draw calls",
                "Wireframe toggle",
            ],
            tr_key(
                "The bar at the viewport's top left: camera speed, grid snap, Shaded or Wireframe, FPS.",
            ),
        ),
        setting(
            Viewport,
            tr_key("Show the ray tracing badge"),
            &["Ray tracing badge", "RTX", "Hide ray tracing"],
            tr_key("The badge that says which ray traced effects are drawing."),
        ),
        setting(
            Viewport,
            tr_key("Show the movement guide"),
            &[
                "Movement guide",
                "Move guide",
                "Snap points",
                "Distance",
                "Drag guide",
            ],
            tr_key("The line, snap points and distance drawn while moving parts."),
        ),
        setting(
            Viewport,
            tr_key("Show lengths in"),
            &[
                "Units",
                "Metric",
                "Imperial",
                "Metres",
                "Meters",
                "Feet",
                "Inches",
                "Millimetres",
                "Measurement",
            ],
            tr_key("The unit lengths are shown in: units, meters, feet and inches."),
        ),
        setting(
            Viewport,
            tr_key("Show colliders"),
            &["Collision shapes", "Physics", "Hitboxes"],
            tr_key("The shape each part collides with."),
        ),
        setting(
            Viewport,
            tr_key("Show raycasts"),
            &["Rays", "Physics debug"],
            tr_key("Recent workspace:Raycast calls during Play."),
        ),
        setting(
            Viewport,
            tr_key("Show bounds"),
            &["Bounding boxes", "Size box"],
            tr_key("Each part's Size box."),
        ),
        setting(
            Viewport,
            tr_key("Show audio emitters"),
            &["Sound", "Audio debug"],
            tr_key("Where each spatial Sound is heard from."),
        ),
        setting(
            Viewport,
            tr_key("Show navigation mesh"),
            &["Nav mesh", "Pathfinding", "Walkable"],
            tr_key("Where characters can walk."),
        ),
        setting(
            Viewport,
            tr_key("Show agent paths"),
            &["Pathfinding", "AI paths"],
            tr_key("The path each NavigationAgent is walking, during Play."),
        ),
        setting(
            Viewport,
            tr_key("Show constraints"),
            &["Welds", "Attachments", "Joints"],
            tr_key("Welds as lines between their parts, and every Attachment."),
        ),
        setting(
            Viewport,
            tr_key("Show contacts"),
            &["Physics debug", "Collisions", "Contact points"],
            tr_key("Where parts touch and how hard they push, during Play."),
        ),
        setting(
            Viewport,
            tr_key("Show bodies"),
            &["Physics debug", "Center of mass", "Sleeping"],
            tr_key("Each moving body's center of mass, awake or asleep, during Play."),
        ),
        setting(
            Viewport,
            tr_key("Show water"),
            &["Physics debug", "Buoyancy", "Floating"],
            tr_key("Where water holds up moving parts, and how hard, during Play."),
        ),
        setting(
            Viewport,
            tr_key("Show streaming"),
            &["Streaming diagnostics", "Streaming radius", "Large worlds"],
            tr_key("What streams around the camera, with World streaming on."),
        ),
        setting(
            Viewport,
            tr_key("Stream while editing"),
            &[
                "Streaming",
                "Large worlds",
                "Editor performance",
                "World partition",
            ],
            tr_key(
                "With World streaming on, leave out what's out of range of the camera while editing, as in Play. What's selected always shows.",
            ),
        ),
        setting(
            Viewport,
            tr_key("Show light probes"),
            &[
                "Global illumination",
                "Probe volumes",
                "Indirect light",
                "Bake",
            ],
            tr_key(
                "Each light probe volume's probes, filled with their baked light, and which bakes are missing or out of date.",
            ),
        ),
        setting(
            Viewport,
            tr_key("Show culling"),
            &["Frustum", "Occlusion", "Culled objects"],
            tr_key("What's drawn and what's culled for the current view."),
        ),
        setting(
            Layout,
            tr_key("Ribbon tabs"),
            &[
                "Custom ribbon tab",
                "Tab icon",
                "Toolbar",
                "Customize ribbon",
            ],
            tr_key(
                "Make your own ribbon tabs from any of the ribbon's groups, with any icon, and edit or delete them.",
            ),
        ),
        setting(
            Project,
            tr_key("Input…"),
            &["Key bindings", "Controls", "Actions", "Project settings"],
            tr_key("The game's actions and the keys bound to them, saved in the project."),
        ),
        setting(
            Project,
            tr_key("Collision Groups…"),
            &["Collision", "Physics groups", "Project settings"],
            tr_key("Which groups of parts pass through each other, saved in the project."),
        ),
        setting(
            Project,
            tr_key("Multiplayer and Steam"),
            &[
                "Steam App ID",
                "Relay",
                "Join code",
                "Hosting",
                "Invite friends",
                "Steam lobby",
            ],
            tr_key("The game's relay and Steam App ID, saved in the project."),
        ),
        setting(
            Security,
            tr_key("Profile"),
            &[
                "Shield",
                "Anti-cheat",
                "Security profile",
                "Strict",
                "Enhanced",
                "shield.json",
            ],
            tr_key(
                "The game's Axcenity Shield profile: Basic, Standard, Enhanced, Strict or Custom.",
            ),
        ),
        setting(
            Security,
            tr_key("Joining"),
            &[
                "Secure connections",
                "Verified identity",
                "Server-moved characters",
            ],
            tr_key("Which players a host lets in: secured joins, proved identities."),
        ),
        setting(
            Security,
            tr_key("Game content"),
            &["Matching content", "Modified files", "Content hash"],
            tr_key(
                "Whether players whose scripts and data aren't the server's are noted or refused.",
            ),
        ),
        setting(
            Security,
            tr_key("Enforcement"),
            &[
                "Kick after flags",
                "Dry run",
                "Actions a minute",
                "Cheaters",
            ],
            tr_key("When flags turn into a kick, and Shield's dry run and cap."),
        ),
        setting(
            Security,
            tr_key("Enforcement steps"),
            &["Ladder", "Warn", "Restrict", "Ban"],
            tr_key("The enforcement ladder: warnings, restrictions, kicks and bans."),
        ),
        setting(
            Security,
            tr_key("Network events"),
            &["NetworkEvent schema", "Cooldown", "Remote arguments"],
            tr_key("What each NetworkEvent and NetworkFunction may carry, and how often."),
        ),
        setting(
            Security,
            tr_key("Currencies"),
            &["Ledger", "Economy", "Money", "Gold"],
            tr_key("How fast each currency may grow and the most it may be."),
        ),
        setting(
            Security,
            tr_key("Item ID attribute"),
            &["Duplicated items", "Dupes", "Serial number"],
            tr_key("The attribute that finds copied items."),
        ),
        setting(
            Security,
            tr_key("Signed builds"),
            &[
                "Sign builds",
                "Developer key",
                "Signature",
                "require-signed-by",
            ],
            tr_key("Signing each build profile's games with your developer key."),
        ),
        setting(
            Security,
            tr_key("Rule bundles"),
            &[
                "Signed rules",
                "shield-rules",
                "minisign",
                "Known-bad builds",
                "Revoked keys",
            ],
            tr_key("Checking a signed Shield rule bundle against this game's policy."),
        ),
        setting(
            Security,
            tr_key("Evidence and bans"),
            &[
                "Evidence file",
                "Security events",
                "Ban list",
                "Flags",
                "Export",
                "shield-export",
            ],
            tr_key(
                "What Shield recorded in Play, and reading an evidence file or a server's export.",
            ),
        ),
        setting(
            Project,
            tr_key("Memory budget"),
            &[
                "Memory limit",
                "RAM budget",
                "Lua memory",
                "Profiler warning",
            ],
            tr_key(
                "Limits the Profiler compares the playing game's memory with, saved in the project.",
            ),
        ),
        setting(
            Graphics,
            tr_key("Quality"),
            &["Graphics preset", "Ultra", "High", "Medium", "Low"],
            tr_key("This computer's quality preset for the viewport and Play."),
        ),
        setting(
            Graphics,
            tr_key("Upscaling"),
            &[
                "Upscaler",
                "FSR",
                "FidelityFX",
                "Super resolution",
                "TAAU",
                "Temporal upscaling",
            ],
            tr_key(
                "How the scene is taken to the window's size below 100% render scale. Low cost.",
            ),
        ),
        setting(
            Graphics,
            tr_key("Upscaling mode"),
            &["Quality", "Balanced", "Performance", "Ultra Performance"],
            tr_key("Named render scales: Quality 67%, Balanced 59%, Performance 50%. High cost."),
        ),
        setting(
            Graphics,
            tr_key("Upscale sharpness"),
            &["RCAS", "Sharpening", "Sharpness"],
            tr_key("How much the upscale sharpens. Free."),
        ),
        setting(
            Graphics,
            tr_key("Render scale"),
            &["Resolution", "Supersampling"],
            tr_key("How many pixels are drawn, before scaling to the window. High cost."),
        ),
        setting(
            Graphics,
            tr_key("Anti-aliasing"),
            &["AA", "MSAA", "TAA", "FXAA", "Jaggies"],
            tr_key("Smoothing jagged edges. Medium cost."),
        ),
        setting(
            Graphics,
            tr_key("Shadow quality"),
            &["Shadow resolution", "Shadow map"],
            tr_key("How sharp and far-reaching shadows are. High cost."),
        ),
        setting(
            Graphics,
            tr_key("Ambient occlusion"),
            &["AO", "SSAO", "GTAO"],
            tr_key("Soft shadows in corners and creases. Low cost."),
        ),
        setting(
            Graphics,
            tr_key("Global illumination"),
            &[
                "GI",
                "Ray traced GI",
                "Bounce light",
                "Indirect light",
                "Baked probes",
            ],
            tr_key(
                "Bounced light: baked probes, or ray traced (in software on GPUs without ray tracing).",
            ),
        ),
        setting(
            Graphics,
            tr_key("Sky and probe reflections"),
            &[
                "Reflection quality",
                "Reflections",
                "Environment map",
                "Reflection probes",
            ],
            tr_key(
                "The sky's environment maps and reflection probes. No frame cost, video memory only.",
            ),
        ),
        setting(
            Graphics,
            tr_key("Screen-space reflections"),
            &["SSR", "Reflections", "Wet", "Puddles"],
            tr_key("Smooth and wet surfaces reflect what's on the screen. Medium cost."),
        ),
        setting(
            Graphics,
            tr_key("Camera reflection probe"),
            &["Reflections", "Reflection probe", "Real-time reflections"],
            tr_key(
                "A reflection probe that follows the camera, so canopies and eaves hide the sky \
             in reflections. Low cost.",
            ),
        ),
        setting(
            Graphics,
            tr_key("Clouds"),
            &["Cloud quality", "Sky", "Volumetric clouds"],
            tr_key("How detailed volumetric clouds are. Low cost."),
        ),
        setting(
            Graphics,
            tr_key("Volumetric fog"),
            &["Fog", "God rays", "Light shafts"],
            tr_key("Fog that lights and shadows shine through. Low cost."),
        ),
        setting(
            Graphics,
            tr_key("Ray tracing"),
            &["RT", "RTX", "Ray tracing status"],
            tr_key("Whether this graphics card can ray trace, and each ray traced effect."),
        ),
        setting(
            Graphics,
            tr_key("Hardware ray tracing"),
            &["RT", "RTX", "Ray queries", "Enable ray tracing"],
            tr_key("Opens the graphics card with ray tracing at the next start."),
        ),
        setting(
            Graphics,
            tr_key("Ray traced shadows"),
            &["RT shadows", "Soft shadows", "Traced shadows"],
            tr_key("The sun's and lamps' shadows traced as rays. High cost."),
        ),
        setting(
            Graphics,
            tr_key("Ray traced ambient occlusion"),
            &["RT AO", "RTAO", "Traced ambient occlusion"],
            tr_key("Corners darkened by short rays, off-screen occluders too. High cost."),
        ),
        setting(
            Graphics,
            tr_key("Ray traced reflections"),
            &["RT reflections", "Mirror", "Traced reflections"],
            tr_key("Glossy surfaces mirror off-screen geometry. Low cost in the worlds measured."),
        ),
        setting(
            Graphics,
            tr_key("Bloom and tone mapping"),
            &["Post-processing", "Bloom", "Tone mapping", "Effects"],
            tr_key("Bloom and tone mapping, when the world's Lighting asks for them. Low cost."),
        ),
        setting(
            Graphics,
            tr_key("Depth of field"),
            &["DOF", "Blur", "Focus"],
            tr_key("Blurring what's out of focus. Low cost."),
        ),
        setting(
            Graphics,
            tr_key("Motion blur"),
            &["Blur"],
            tr_key("Blurring fast movement. Low cost."),
        ),
        setting(
            Graphics,
            tr_key("Lens effects"),
            &[
                "Vignette",
                "Film grain",
                "Chromatic aberration",
                "Sharpen",
                "Sun rays",
            ],
            tr_key("Every lens effect on or off at once. No frame cost."),
        ),
        setting(
            Graphics,
            tr_key("Shadow distance"),
            &["Shadow range", "Cascades"],
            tr_key("How far from the camera shadows are drawn (Advanced). Shorter isn't cheaper."),
        ),
        setting(
            Graphics,
            tr_key("Contact shadows"),
            &["Small shadows"],
            tr_key("Short screen-space shadows where things touch (Advanced). Low cost."),
        ),
        setting(
            Graphics,
            tr_key("Texture quality"),
            &["Texture resolution", "Mipmaps"],
            tr_key("How detailed textures are (Advanced). Video memory only."),
        ),
        setting(
            Graphics,
            tr_key("Texture memory"),
            &["VRAM", "Texture budget", "GPU memory"],
            tr_key("How much graphics memory textures may use (Advanced)."),
        ),
        setting(
            Graphics,
            tr_key("Ray tracing distance"),
            &["RT distance", "Ray reach", "Ray traced scene"],
            tr_key("How far rays see from the camera (Advanced). High CPU cost when far."),
        ),
        setting(
            Graphics,
            tr_key("Ray traced shadow resolution"),
            &["Half resolution shadows", "RT shadow resolution"],
            tr_key(
                "Traced shadows from every pixel or one in four (Advanced). Half saves about 55%.",
            ),
        ),
        setting(
            Graphics,
            tr_key("Real-time GI (raster)"),
            &[
                "Real-time GI",
                "Realtime GI",
                "Light probes",
                "Bounce light",
            ],
            tr_key(
                "Light probe volumes drawn again as the light changes, without ray tracing (Advanced). High CPU cost.",
            ),
        ),
        setting(
            Graphics,
            tr_key("Vignette"),
            &["Dark corners", "Lens effect"],
            tr_key("Darkening the screen's corners (Advanced)."),
        ),
        setting(
            Graphics,
            tr_key("Film grain"),
            &["Noise", "Grain", "Lens effect"],
            tr_key("A film-like noise over the picture (Advanced)."),
        ),
        setting(
            Graphics,
            tr_key("Chromatic aberration"),
            &["Color fringing", "Lens effect"],
            tr_key("Color fringes towards the screen's edges (Advanced)."),
        ),
        setting(
            Graphics,
            tr_key("Sharpen"),
            &["Sharpness", "Sharpening", "Lens effect"],
            tr_key("Crisper edges after scaling (Advanced)."),
        ),
        setting(
            Graphics,
            tr_key("Sun rays"),
            &["God rays", "Light shafts", "Sun shafts", "Lens effect"],
            tr_key("Beams of sunlight through gaps, from a SunRaysEffect (Advanced)."),
        ),
        setting(
            Graphics,
            tr_key("Lens flare"),
            &["Flare", "Ghosts", "Lens dirt", "Lens effect"],
            tr_key("Ghosts and lens dirt around bright lights, from a LensFlareEffect (Advanced)."),
        ),
        setting(
            Graphics,
            tr_key("In use"),
            &["Effective settings", "GPU limits"],
            tr_key("What's in use once the graphics card's limits are applied, and why."),
        ),
        setting(
            Shortcuts,
            tr_key("Shortcuts"),
            &[
                "Keyboard shortcuts",
                "Hotkeys",
                "Keybindings",
                "Keys",
                "Rebind",
                "Customize shortcuts",
            ],
            tr_key("Search and rebind the keys the editor knows."),
        ),
        setting(
            Accessibility,
            tr_key("Reduce motion"),
            &["Animations", "Fades", "Motion sickness"],
            tr_key("Turns off hover fades, popup fades and smooth scrolling."),
        ),
        setting(
            Accessibility,
            tr_key("Increase contrast"),
            &["High contrast", "Contrast", "Low vision", "Outlines"],
            tr_key("Stronger outlines, borders, faint text and focus rings."),
        ),
        setting(
            Accessibility,
            tr_key("Frame rate limit"),
            &[
                "Steady frame rate",
                "FPS cap",
                "FPS limit",
                "Held",
                "VSync",
                "Refresh rate",
                "OLED flicker",
                "FreeSync",
                "G-Sync",
                "VRR",
            ],
            tr_key(
                "No limit by default; a limit shows frames at a fixed rate so a variable-refresh display doesn't flicker.",
            ),
        ),
        setting(
            Accessibility,
            tr_key("Hold the refresh rate steady"),
            &["Flicker", "OLED", "Idle"],
            tr_key(
                "Keeps drawing while the editor has focus, for displays that flicker as the rate drops.",
            ),
        ),
        setting(
            Accessibility,
            tr_key("Readability"),
            &["Contrast", "Text size"],
            tr_key("Contrast in both themes, and how to make text larger."),
        ),
        setting(
            Accessibility,
            tr_key("Keyboard"),
            &["Tab navigation", "Focus ring"],
            tr_key("Moving between controls with Tab."),
        ),
        setting(
            Updates,
            tr_key("Update channel"),
            &["Stable", "Beta", "Development", "Alpha", "Pre-release"],
            tr_key("Which releases the editor tells you about."),
        ),
        setting(
            Updates,
            tr_key("Automatic checks"),
            &["Check for updates", "Update check", "New version"],
            tr_key("How often the editor looks for a new release, and Check now."),
        ),
        setting(
            Assistant,
            tr_key("Add a model"),
            &[
                "AI assistant",
                "Chat",
                "Claude",
                "ChatGPT",
                "OpenAI",
                "Gemini",
                "Ollama",
                "LM Studio",
                "API key",
                "Model",
            ],
            tr_key("Connect an AI model for the Assistant panel, with its key."),
        ),
        setting(
            Assistant,
            tr_key("What the assistant may do"),
            &[
                "Assistant permissions",
                "Ask first",
                "Look only",
                "Don't ask",
            ],
            tr_key("Whether the assistant asks before deleting, saving or replacing terrain."),
        ),
        setting(
            Ai,
            tr_key("Allow AI connections"),
            &[
                "MCP",
                "Claude Code",
                "Google Antigravity",
                "Antigravity",
                "ChatGPT",
                "Cursor",
                "Codex",
                "AI agent",
            ],
            tr_key("Let AI clients work in this window instead of a copy without one."),
        ),
        setting(
            Ai,
            tr_key("The most a client may do"),
            &[
                "AI mode",
                "Read only",
                "Full access",
                "--mode",
                "Permissions",
            ],
            tr_key("Caps the mode an AI client gets in this window, whatever it asks for."),
        ),
        setting(
            Ai,
            tr_key("Let clients import from the folders they name"),
            &["--allow-import", "Import folders", "AI import"],
            tr_key("Whether an AI client may copy files from outside the project."),
        ),
        setting(
            TeamCreate,
            tr_key("Your name and color"),
            &[
                "Your name in Collaborate",
                "Collaborator color",
                "Identity",
                "Device key",
            ],
            tr_key("How others see you in a Collaborate session."),
        ),
        setting(
            TeamCreate,
            tr_key("New invites"),
            &["Invite link", "Invite expiry", "Default invite role"],
            tr_key("The role new Collaborate invites give, and how long they work."),
        ),
    ]
};

/// What [`find_setting`] asked for: the row, when, and whether it was
/// scrolled to yet.
#[derive(Clone)]
pub(super) struct Finding {
    name: &'static str,
    since: f64,
    scrolled: bool,
}

/// How long a found row stays outlined, in seconds.
pub(super) const FOUND_SECONDS: f64 = 2.0;

pub(super) fn finding_id() -> egui::Id {
    egui::Id::new("settings find")
}

/// Scrolls the Settings window to the row called `name` the next time its
/// page is drawn, and outlines it for a moment.
pub(in crate::app) fn find_setting(ctx: &egui::Context, name: &'static str) {
    let since = ctx.input(|input| input.time);
    ctx.data_mut(|data| {
        data.insert_temp(
            finding_id(),
            Finding {
                name,
                since,
                scrolled: false,
            },
        );
    });
}

/// A section label that search can find.
pub(in crate::app) fn section(ui: &mut egui::Ui, name: &str) {
    let palette = theme::palette(ui.ctx());
    let row = ui.label(widgets::micro(tr(name), palette.text_weak));
    found(ui, &row, name);
}

/// [`section`] with ↺ after its label while `value` isn't `start`, how a
/// new install starts (Paul 2026-12-25: "for each setting ... a reset
/// option for me to click to have it go back to normal"). The ↺ is as
/// small as the label, so the page doesn't move when it shows.
pub(in crate::app) fn section_with_reset<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    start: &T,
) {
    if value == start {
        section(ui, name);
        return;
    }
    ui.horizontal(|ui| {
        section(ui, name);
        let palette = theme::palette(ui.ctx());
        let reset = egui::Button::new(
            egui::RichText::new(icons::ARROW_COUNTER_CLOCKWISE)
                .size(type_scale::CAPTION)
                .color(palette.text_secondary),
        )
        .frame(false)
        .small();
        if ui
            .add(reset)
            .on_hover_text(tr("Changed. Click to set it back to how it starts."))
            .clicked()
        {
            *value = start.clone();
        }
    });
}

/// A row's label that search can find.
pub(super) fn found_label(ui: &mut egui::Ui, name: &str) {
    let row = ui.label(tr(name));
    found(ui, &row, name);
}

/// The row search is showing, while it's outlined: a page with folded rows
/// opens the fold that holds it.
pub(super) fn sought_setting(ctx: &egui::Context) -> Option<&'static str> {
    ctx.data(|data| data.get_temp::<Finding>(finding_id()))
        .map(|finding| finding.name)
}

/// If search asked for the row `name` (drawn as `row`), scrolls to it once
/// and outlines it in the accent, fading.
pub(in crate::app) fn found(ui: &egui::Ui, row: &egui::Response, name: &str) {
    let Some(mut finding) = ui.data(|data| data.get_temp::<Finding>(finding_id())) else {
        return;
    };
    if finding.name != name {
        return;
    }
    let age = ui.input(|input| input.time) - finding.since;
    if age > FOUND_SECONDS {
        ui.data_mut(|data| data.remove::<Finding>(finding_id()));
        return;
    }
    if !finding.scrolled {
        row.scroll_to_me(Some(egui::Align::Center));
        finding.scrolled = true;
        ui.data_mut(|data| data.insert_temp(finding_id(), finding));
        #[cfg(test)]
        ui.data_mut(|data| data.insert_temp(egui::Id::new("settings found"), name.to_owned()));
    }
    let palette = theme::palette(ui.ctx());
    let strength = (1.0 - age / FOUND_SECONDS).clamp(0.0, 1.0) as f32;
    let rect = row.rect.expand2(egui::vec2(6.0, 3.0));
    ui.painter().rect(
        rect,
        theme::radius::CONTROL,
        palette.accent_soft.gamma_multiply(0.5 * strength),
        egui::Stroke::new(1.5_f32, palette.accent.gamma_multiply(strength)),
        egui::StrokeKind::Outside,
    );
    ui.ctx().request_repaint();
}
