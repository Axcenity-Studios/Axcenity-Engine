#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "HomesteadWorld.generated.h"

class UStaticMesh;
class UInstancedStaticMeshComponent;

/// One model of the engine's dump: its mesh with the engine's levels of
/// detail, and for painted foliage a copy of each level that casts no
/// shadow (levels 0, 0 without shadow, 1, 1 without shadow, ...).
USTRUCT()
struct FHomesteadModel
{
	GENERATED_BODY()

	UPROPERTY()
	TObjectPtr<UStaticMesh> Mesh;

	/// The engine's levels (1 to 3); a foliage mesh has twice as many LODs.
	UPROPERTY()
	int32 Levels = 1;

	UPROPERTY()
	bool bFoliage = false;

	/// The cull distance over the sphere's radius, the same for every copy
	/// of the model (0: never culled).
	UPROPERTY()
	float CullOverRadius = 0.f;
};

/// Every instance of the dump, as instanced static mesh components (a
/// model's instances grouped by cull distance), with the engine's drawing
/// rules: a simpler level below 30% and 12% of the screen's height (its
/// bounding sphere's), no shadow past 35% of its cull distance, and nothing
/// past the cull distance, fading over the last tenth.
UCLASS()
class HOMESTEADUE_API AHomesteadWorld : public AActor
{
	GENERATED_BODY()

public:
	AHomesteadWorld();

	UPROPERTY()
	TArray<FHomesteadModel> Models;

	UPROPERTY()
	int32 Instances = 0;

	/// The engine's LOD_SCREEN_SIZES and SHADOW_REACH (render/src/renderer/lod.rs).
	static constexpr float LodScreenSizes[3] = {0.3f, 0.12f, 0.05f};
	static constexpr float ShadowReach = 0.35f;

	/// The screen sizes of a model's LODs for a camera of this vertical
	/// field of view: the engine drops a plant's shadow by distance, and
	/// Unreal picks a level by its size on screen.
	static void ScreenSizes(const FHomesteadModel& Model, float VerticalFovDegrees, TArray<float>& Out);

	/// Sets every foliage mesh's LOD screen sizes for this field of view and
	/// remakes the instances' render state.
	void BakeLods(float VerticalFovDegrees);

private:
	float BakedFov = -1.f;
};
