#pragma once

#include "CoreMinimal.h"

/// Rebuilds Desert Homestead from the engine's dump (written by
/// dump/dump.sh and export_terrain.py, then unreal/prepare.py) as
/// /Game/Homestead/Homestead: textures in the formats the engine gives the
/// GPU, a material instance a material, a static mesh a model with the
/// engine's levels of detail, two landscapes, the sun, sky, fog, clouds and
/// look, and the benchmark.
///
/// It runs in the editor, which needs to render for the landscapes'
/// merged textures: `UnrealEditor HomesteadUE.uproject -HomesteadImport=<dump>`
/// imports, saves and quits.
namespace HomesteadImport
{
	/// Imports everything; false (with the reason logged) if it failed.
	bool Run(const FString& Dump);
}
