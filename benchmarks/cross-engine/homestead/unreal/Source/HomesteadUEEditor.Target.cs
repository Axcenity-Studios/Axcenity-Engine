using UnrealBuildTool;

public class HomesteadUEEditorTarget : TargetRules
{
	public HomesteadUEEditorTarget(TargetInfo Target) : base(Target)
	{
		Type = TargetType.Editor;
		DefaultBuildSettings = BuildSettingsVersion.Latest;
		IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
		ExtraModuleNames.AddRange(new[] { "HomesteadUE", "HomesteadUEEditor" });
	}
}
