using UnrealBuildTool;

public class HomesteadUEEditor : ModuleRules
{
	public HomesteadUEEditor(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
		PrivateDependencyModuleNames.AddRange(new[] {
			"Core", "CoreUObject", "Engine", "UnrealEd", "AssetTools", "AssetRegistry", "MeshDescription",
			"StaticMeshDescription", "MaterialEditor", "Landscape", "LandscapeEditor", "Json", "ImageWrapper",
			"RenderCore", "RHI", "HomesteadUE" });
	}
}
