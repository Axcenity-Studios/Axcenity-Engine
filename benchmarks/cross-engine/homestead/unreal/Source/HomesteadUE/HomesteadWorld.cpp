#include "HomesteadWorld.h"

#include "Components/InstancedStaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "StaticMeshResources.h"

AHomesteadWorld::AHomesteadWorld()
{
	PrimaryActorTick.bCanEverTick = false;
	RootComponent = CreateDefaultSubobject<USceneComponent>(TEXT("Root"));
}

void AHomesteadWorld::ScreenSizes(const FHomesteadModel& Model, float VerticalFovDegrees, TArray<float>& Out)
{
	Out.Reset();
	const int32 Levels = FMath::Clamp(Model.Levels, 1, 3);
	// Level l is drawn from its lower edge (the next level's size, or 0)
	// up to its upper edge (the level before's).
	auto Upper = [&](int32 Level) { return Level == 0 ? 1.f : LodScreenSizes[Level - 1]; };
	auto Lower = [&](int32 Level) { return Level + 1 < Levels ? LodScreenSizes[Level] : 0.f; };
	if (!Model.bFoliage)
	{
		for (int32 Level = 0; Level < Levels; ++Level)
		{
			Out.Add(Upper(Level));
		}
		return;
	}
	// A plant casts no shadow past ShadowReach of its cull distance: below
	// this size on screen (a size, as the cull distance is the same share
	// of every copy's radius).
	const float TanHalf = FMath::Tan(FMath::DegreesToRadians(VerticalFovDegrees * 0.5f));
	const float ShadowSize = Model.CullOverRadius > 0.f ? 1.f / (ShadowReach * Model.CullOverRadius * TanHalf) : 0.f;
	// Each level with its shadow, then without: Unreal draws LOD i while
	// the size is under ScreenSize[i] and at least ScreenSize[i + 1].
	for (int32 Level = 0; Level < Levels; ++Level)
	{
		Out.Add(Upper(Level));
		Out.Add(FMath::Clamp(ShadowSize, Lower(Level), Upper(Level)));
	}
}

void AHomesteadWorld::BakeLods(float VerticalFovDegrees)
{
	if (FMath::IsNearlyEqual(BakedFov, VerticalFovDegrees))
	{
		return;
	}
	BakedFov = VerticalFovDegrees;
	TArray<float> Sizes;
	for (const FHomesteadModel& Model : Models)
	{
		if (!Model.bFoliage || !Model.Mesh)
		{
			continue;
		}
		FStaticMeshRenderData* RenderData = Model.Mesh->GetRenderData();
		if (!RenderData)
		{
			continue;
		}
		ScreenSizes(Model, VerticalFovDegrees, Sizes);
		const int32 Count = FMath::Min(Sizes.Num(), RenderData->LODResources.Num());
		for (int32 Lod = 0; Lod < Count; ++Lod)
		{
			RenderData->ScreenSize[Lod].Default = Sizes[Lod];
		}
	}
	TArray<UInstancedStaticMeshComponent*> Parts;
	GetComponents(Parts);
	for (UInstancedStaticMeshComponent* Part : Parts)
	{
		Part->MarkRenderStateDirty();
	}
}
