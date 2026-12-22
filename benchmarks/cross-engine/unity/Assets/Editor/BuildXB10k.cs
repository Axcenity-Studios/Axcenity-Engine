// Builds the XB10k Windows player from the command line:
//   Unity.exe -batchmode -quit -projectPath . -executeMethod BuildXB10k.Build -logFile build.log
// or the Linux one (Vulkan; IL2CPP when the module is installed, else Mono):
//   Unity -batchmode -nographics -quit -projectPath . -executeMethod BuildXB10k.BuildLinux -logFile build.log
// It makes an empty scene (Bootstrap builds everything at startup), turns on
// URP if the project has no render pipeline yet, and writes Builds/XB10k.exe.
using System.IO;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;

public static class BuildXB10k
{
    const string ScenePath = "Assets/XB10k/XB10k.unity";

    [MenuItem("XB10k/Build Windows Player")]
    public static void Build() => BuildFor(BuildTarget.StandaloneWindows64, Path.Combine("Builds", "XB10k.exe"));

    [MenuItem("XB10k/Build Linux Player")]
    public static void BuildLinux()
    {
        // Vulkan only, as the Homestead port (README.md there, "Unity on Linux").
        PlayerSettings.SetUseDefaultGraphicsAPIs(BuildTarget.StandaloneLinux64, false);
        PlayerSettings.SetGraphicsAPIs(BuildTarget.StandaloneLinux64, new[] { GraphicsDeviceType.Vulkan });
        // IL2CPP where its Linux module is installed (Variations/il2cpp), else Mono.
        var engines = Path.Combine(EditorApplication.applicationContentsPath, "PlaybackEngines", "LinuxStandaloneSupport", "Variations");
        bool il2cpp = Directory.Exists(engines) && Directory.GetDirectories(engines, "*il2cpp*").Length > 0;
        PlayerSettings.SetScriptingBackend(UnityEditor.Build.NamedBuildTarget.Standalone,
            il2cpp ? ScriptingImplementation.IL2CPP : ScriptingImplementation.Mono2x);
        Debug.Log("XB10K_BUILD scripting backend " + (il2cpp ? "IL2CPP" : "Mono"));
        BuildFor(BuildTarget.StandaloneLinux64, Path.Combine("Builds", "XB10k.x86_64"));
    }

    static void BuildFor(BuildTarget target, string location)
    {
        EnsurePipeline();
        EnsureLitMaterial();
        // README: sun shadows reach 700 units (URP's default 50 draws none
        // from the benchmark camera). Cascades and resolution stay default.
        if (GraphicsSettings.defaultRenderPipeline is UniversalRenderPipelineAsset urp)
        {
            urp.shadowDistance = 700f;
            EditorUtility.SetDirty(urp);
            AssetDatabase.SaveAssets();
        }
        var scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
        var cam = new GameObject("Main Camera").AddComponent<Camera>();
        cam.tag = "MainCamera";
        if (GraphicsSettings.defaultRenderPipeline != null)
            cam.gameObject.AddComponent<UniversalAdditionalCameraData>();
        EditorSceneManager.SaveScene(scene, ScenePath);

        PlayerSettings.fullScreenMode = FullScreenMode.Windowed;
        PlayerSettings.defaultScreenWidth = 1920;
        PlayerSettings.defaultScreenHeight = 1080;
        PlayerSettings.resizableWindow = false;
        PlayerSettings.runInBackground = true;
        PlayerSettings.productName = "XB10k";

        var report = BuildPipeline.BuildPlayer(new BuildPlayerOptions
        {
            scenes = new[] { ScenePath },
            locationPathName = location,
            target = target,
            options = BuildOptions.None,
        });
        Debug.Log("XB10K_BUILD " + report.summary.result);
        if (Application.isBatchMode)
            EditorApplication.Exit(report.summary.result == UnityEditor.Build.Reporting.BuildResult.Succeeded ? 0 : 1);
    }

    // Nothing in the empty scene uses URP's Lit shader, so a player build
    // strips it and Shader.Find returns null. A material in Resources keeps
    // it in the build; Bootstrap takes its shader from there.
    static void EnsureLitMaterial()
    {
        const string path = "Assets/XB10k/Resources/XB10kLit.mat";
        if (AssetDatabase.LoadAssetAtPath<Material>(path) != null) return;
        Directory.CreateDirectory("Assets/XB10k/Resources");
        AssetDatabase.CreateAsset(new Material(Shader.Find("Universal Render Pipeline/Lit")), path);
        AssetDatabase.SaveAssets();
    }

    // A new Unity 6 project from the Universal 3D template uses URP; this
    // does the same for a project made from the command line.
    static void EnsurePipeline()
    {
        if (GraphicsSettings.defaultRenderPipeline != null) return;
        var rendererData = ScriptableObject.CreateInstance<UniversalRendererData>();
        AssetDatabase.CreateAsset(rendererData, "Assets/XB10k/XB10k_Renderer.asset");
        var asset = UniversalRenderPipelineAsset.Create(rendererData);
        AssetDatabase.CreateAsset(asset, "Assets/XB10k/XB10k_URP.asset");
        GraphicsSettings.defaultRenderPipeline = asset;
        for (int i = 0; i < QualitySettings.names.Length; i++)
        {
            QualitySettings.SetQualityLevel(i, false);
            QualitySettings.renderPipeline = asset;
        }
        AssetDatabase.SaveAssets();
    }
}
