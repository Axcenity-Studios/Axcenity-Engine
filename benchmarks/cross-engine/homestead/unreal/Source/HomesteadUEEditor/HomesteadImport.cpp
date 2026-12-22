#include "HomesteadImport.h"

#include "AssetCompilingManager.h"
#include "AssetRegistry/AssetRegistryModule.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Components/InstancedStaticMeshComponent.h"
#include "Components/SkyAtmosphereComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/VolumetricCloudComponent.h"
#include "Dom/JsonObject.h"
#include "Editor.h"
#include "Engine/DirectionalLight.h"
#include "Engine/ExponentialHeightFog.h"
#include "Engine/PostProcessVolume.h"
#include "Engine/SkyLight.h"
#include "Engine/StaticMesh.h"
#include "Engine/Texture2D.h"
#include "FileHelpers.h"
#include "GameFramework/WorldSettings.h"
#include "HomesteadBench.h"
#include "HomesteadWorld.h"
#include "IImageWrapper.h"
#include "IImageWrapperModule.h"
#include "Landscape.h"
#include "LandscapeEditorSubsystem.h"
#include "LandscapeLayerInfoObject.h"
#include "MaterialEditingLibrary.h"
#include "Materials/Material.h"
#include "Materials/MaterialExpressionAdd.h"
#include "Materials/MaterialExpressionAppendVector.h"
#include "Materials/MaterialExpressionComponentMask.h"
#include "Materials/MaterialExpressionConstant.h"
#include "Materials/MaterialExpressionConstant3Vector.h"
#include "Materials/MaterialExpressionDivide.h"
#include "Materials/MaterialExpressionLandscapeLayerBlend.h"
#include "Materials/MaterialExpressionMultiply.h"
#include "Materials/MaterialExpressionOneMinus.h"
#include "Materials/MaterialExpressionScalarParameter.h"
#include "Materials/MaterialExpressionStaticSwitchParameter.h"
#include "Materials/MaterialExpressionTextureCoordinate.h"
#include "Materials/MaterialExpressionTextureSample.h"
#include "Materials/MaterialExpressionTextureSampleParameter2D.h"
#include "Materials/MaterialExpressionVectorParameter.h"
#include "Materials/MaterialExpressionWorldPosition.h"
#include "Materials/MaterialInstanceConstant.h"
#include "MeshDescription.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Modules/ModuleManager.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "StaticMeshAttributes.h"
#include "Subsystems/EditorAssetSubsystem.h"
#include "UObject/Package.h"
#include "UObject/SavePackage.h"

DEFINE_LOG_CATEGORY_STATIC(LogHomesteadImport, Log, All);

/// Whether this import is for the ray traced build (`-HomesteadRayTracing`
/// on the editor's command line, setup.sh rt): meshes get distance fields
/// and Lumen cards; everything else is imported as for the raster port.
static bool RayTracedBuild()
{
	return FParse::Param(FCommandLine::Get(), TEXT("HomesteadRayTracing"));
}

namespace HomesteadImport
{
namespace
{
	const FString Root = TEXT("/Game/Homestead");

	/// The engine's (x, y, z) in Unreal's axes: (-z, x, y).
	FVector3f ToUnreal(float X, float Y, float Z) { return FVector3f(-Z, X, Y); }

	FLinearColor Srgb(const TArray<TSharedPtr<FJsonValue>>& C, float Alpha = 1.f)
	{
		return FLinearColor::FromSRGBColor(FColor(
			FMath::Clamp(FMath::RoundToInt(C[0]->AsNumber() * 255.0), 0, 255),
			FMath::Clamp(FMath::RoundToInt(C[1]->AsNumber() * 255.0), 0, 255),
			FMath::Clamp(FMath::RoundToInt(C[2]->AsNumber() * 255.0), 0, 255))).CopyWithNewOpacity(Alpha);
	}

	TSharedPtr<FJsonObject> ReadJson(const FString& Path)
	{
		FString Text;
		if (!FFileHelper::LoadFileToString(Text, *Path))
		{
			UE_LOG(LogHomesteadImport, Error, TEXT("can't read %s"), *Path);
			return nullptr;
		}
		TSharedPtr<FJsonObject> Object;
		FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Object);
		return Object;
	}

	template <typename T>
	T* NewAsset(const FString& Path, const FString& Name)
	{
		UPackage* Package = CreatePackage(*(Path / Name));
		Package->FullyLoad();
		T* Asset = NewObject<T>(Package, *Name, RF_Public | RF_Standalone);
		FAssetRegistryModule::AssetCreated(Asset);
		Package->MarkPackageDirty();
		return Asset;
	}

	template <typename T>
	T* Expression(UMaterial* Material, int32 X, int32 Y)
	{
		return Cast<T>(UMaterialEditingLibrary::CreateMaterialExpression(Material, T::StaticClass(), X, Y));
	}

	UMaterialExpressionScalarParameter* Scalar(UMaterial* Material, const TCHAR* Name, float Default, int32 X, int32 Y)
	{
		auto* E = Expression<UMaterialExpressionScalarParameter>(Material, X, Y);
		E->ParameterName = Name;
		E->DefaultValue = Default;
		return E;
	}

	UMaterialExpressionStaticSwitchParameter* Switch(UMaterial* Material, const TCHAR* Name, UMaterialExpression* IfTrue, int32 TrueOutput,
		UMaterialExpression* IfFalse, int32 FalseOutput, int32 X, int32 Y)
	{
		auto* E = Expression<UMaterialExpressionStaticSwitchParameter>(Material, X, Y);
		E->ParameterName = Name;
		E->DefaultValue = false;
		E->A.Connect(TrueOutput, IfTrue);
		E->B.Connect(FalseOutput, IfFalse);
		return E;
	}

	template <typename T>
	T* Binary(UMaterial* Material, UMaterialExpression* A, int32 AOut, UMaterialExpression* B, int32 BOut, int32 X, int32 Y)
	{
		T* E = Expression<T>(Material, X, Y);
		E->A.Connect(AOut, A);
		E->B.Connect(BOut, B);
		return E;
	}

	/// A dump image as a texture, in the format the engine gives the GPU:
	/// color as sRGB BC7, normal maps as BC5, masks as plain BC7.
	UTexture2D* Texture(const FString& File, const FString& Name, bool bNormal, bool bMask, bool bFlipGreen)
	{
		TArray<uint8> Bytes;
		if (!FFileHelper::LoadFileToArray(Bytes, *File))
		{
			UE_LOG(LogHomesteadImport, Warning, TEXT("no image %s"), *File);
			return nullptr;
		}
		IImageWrapperModule& Images = FModuleManager::LoadModuleChecked<IImageWrapperModule>(TEXT("ImageWrapper"));
		const EImageFormat Format = Images.DetectImageFormat(Bytes.GetData(), Bytes.Num());
		TSharedPtr<IImageWrapper> Image = Images.CreateImageWrapper(Format);
		TArray<uint8> Raw;
		if (!Image.IsValid() || !Image->SetCompressed(Bytes.GetData(), Bytes.Num()) || !Image->GetRaw(ERGBFormat::BGRA, 8, Raw))
		{
			UE_LOG(LogHomesteadImport, Warning, TEXT("can't decode %s"), *File);
			return nullptr;
		}
		UTexture2D* Texture = NewAsset<UTexture2D>(Root / TEXT("Textures"), Name);
		Texture->Source.Init(Image->GetWidth(), Image->GetHeight(), 1, 1, TSF_BGRA8, Raw.GetData());
		Texture->SRGB = !bNormal && !bMask;
		Texture->CompressionSettings = bNormal ? TC_Normalmap : TC_BC7;
		Texture->LODGroup = bNormal ? TEXTUREGROUP_WorldNormalMap : TEXTUREGROUP_World;
		Texture->bFlipGreenChannel = bNormal && bFlipGreen;
		Texture->MipGenSettings = TMGS_FromTextureGroup;
		Texture->NeverStream = true;
		Texture->PostEditChange();
		return Texture;
	}

	/// What every dump material is an instance of: the engine's standard
	/// material, with each map behind a switch, the blend mode, sidedness
	/// and shading model set per instance.
	UMaterial* MasterMaterial()
	{
		UMaterial* M = NewAsset<UMaterial>(Root / TEXT("Materials"), TEXT("M_Homestead"));
		bool bRecompile = false;
		M->SetMaterialUsage(bRecompile, MATUSAGE_InstancedStaticMeshes);
		M->DitheredLODTransition = true;
		M->bTangentSpaceNormal = true;
		UTexture* White = LoadObject<UTexture>(nullptr, TEXT("/Engine/EngineResources/WhiteSquareTexture.WhiteSquareTexture"));
		// The mask's default: white, read as plain values (a linear
		// sampler can't take the engine's sRGB white).
		UTexture2D* LinearWhite = NewAsset<UTexture2D>(Root / TEXT("Textures"), TEXT("T_LinearWhite"));
		{
			const FColor Texels[16] = {FColor::White, FColor::White, FColor::White, FColor::White, FColor::White, FColor::White, FColor::White, FColor::White,
				FColor::White, FColor::White, FColor::White, FColor::White, FColor::White, FColor::White, FColor::White, FColor::White};
			LinearWhite->Source.Init(4, 4, 1, 1, TSF_BGRA8, reinterpret_cast<const uint8*>(Texels));
			LinearWhite->SRGB = false;
			LinearWhite->CompressionSettings = TC_BC7;
			LinearWhite->PostEditChange();
		}
		UTexture* Flat = LoadObject<UTexture>(nullptr, TEXT("/Engine/EngineMaterials/DefaultNormal.DefaultNormal"));

		// The texture coordinates, scaled then shifted.
		auto* Coords = Expression<UMaterialExpressionTextureCoordinate>(M, -1600, 0);
		auto* ScaleUV = Binary<UMaterialExpressionAppendVector>(M, Scalar(M, TEXT("ScaleU"), 1.f, -1800, 100), 0,
			Scalar(M, TEXT("ScaleV"), 1.f, -1800, 200), 0, -1600, 150);
		auto* OffsetUV = Binary<UMaterialExpressionAppendVector>(M, Scalar(M, TEXT("OffsetU"), 0.f, -1800, 300), 0,
			Scalar(M, TEXT("OffsetV"), 0.f, -1800, 400), 0, -1600, 350);
		auto* UV = Binary<UMaterialExpressionAdd>(M, Binary<UMaterialExpressionMultiply>(M, Coords, 0, ScaleUV, 0, -1400, 100), 0, OffsetUV, 0, -1250, 100);

		auto Sample = [&](const TCHAR* Name, UTexture* Default, EMaterialSamplerType Type, int32 Y)
		{
			auto* E = Expression<UMaterialExpressionTextureSampleParameter2D>(M, -1000, Y);
			E->ParameterName = Name;
			E->Texture = Default;
			E->SamplerType = Type;
			E->Coordinates.Connect(0, UV);
			return E;
		};
		auto* Tint = Expression<UMaterialExpressionVectorParameter>(M, -1000, -300);
		Tint->ParameterName = TEXT("BaseColor");
		Tint->DefaultValue = FLinearColor::White;
		auto* BaseMap = Sample(TEXT("BaseMap"), White, SAMPLERTYPE_Color, -100);
		// Color, and opacity: the map's times the material's.
		auto* Colored = Binary<UMaterialExpressionMultiply>(M, BaseMap, 0, Tint, 0, -700, -200);
		auto* Base = Switch(M, TEXT("HasBaseMap"), Colored, 0, Tint, 0, -450, -250);
		auto* Opacity = Scalar(M, TEXT("Opacity"), 1.f, -700, 0);
		auto* Alpha = Switch(M, TEXT("HasBaseMap"), Binary<UMaterialExpressionMultiply>(M, BaseMap, 4, Opacity, 0, -600, 50), 0, Opacity, 0, -450, 0);

		auto* NormalMap = Sample(TEXT("NormalMap"), Flat, SAMPLERTYPE_Normal, 200);
		auto* Strength = Scalar(M, TEXT("NormalScale"), 1.f, -1000, 450);
		auto* One = Expression<UMaterialExpressionConstant>(M, -1000, 550);
		One->R = 1.f;
		auto* StrengthXY = Binary<UMaterialExpressionAppendVector>(M, Strength, 0, Strength, 0, -800, 450);
		auto* StrengthXYZ = Binary<UMaterialExpressionAppendVector>(M, StrengthXY, 0, One, 0, -650, 450);
		auto* Bent = Binary<UMaterialExpressionMultiply>(M, NormalMap, 0, StrengthXYZ, 0, -600, 250);
		auto* Up = Expression<UMaterialExpressionConstant3Vector>(M, -600, 350);
		Up->Constant = FLinearColor(0.f, 0.f, 1.f);
		auto* Normal = Switch(M, TEXT("HasNormalMap"), Bent, 0, Up, 0, -450, 250);

		// The mask: red metalness, green occlusion, alpha smoothness, with
		// the material's own factors already in.
		auto* Mask = Sample(TEXT("MaskMap"), LinearWhite, SAMPLERTYPE_LinearColor, 650);
		auto* Metal = Switch(M, TEXT("HasMaskMap"), Mask, 1, Scalar(M, TEXT("Metallic"), 0.f, -700, 650), 0, -450, 600);
		auto* Smooth = Expression<UMaterialExpressionOneMinus>(M, -700, 750);
		Smooth->Input.Connect(4, Mask);
		auto* Rough = Switch(M, TEXT("HasMaskMap"), Smooth, 0, Scalar(M, TEXT("Roughness"), 0.5f, -700, 850), 0, -450, 750);
		auto* Occlusion = Switch(M, TEXT("HasMaskMap"), Mask, 2, One, 0, -450, 900);

		auto* Glow = Expression<UMaterialExpressionVectorParameter>(M, -1000, 1000);
		Glow->ParameterName = TEXT("Emissive");
		Glow->DefaultValue = FLinearColor::Black;
		auto* GlowMap = Sample(TEXT("EmissiveMap"), White, SAMPLERTYPE_Color, 1100);
		auto* Emissive = Switch(M, TEXT("HasEmissiveMap"), Binary<UMaterialExpressionMultiply>(M, GlowMap, 0, Glow, 0, -700, 1100), 0, Glow, 0, -450, 1050);

		// Leaves let light through: the color times how much.
		auto* Through = Binary<UMaterialExpressionMultiply>(M, Base, 0, Scalar(M, TEXT("Translucency"), 0.f, -700, 1300), 0, -450, 1300);

		UMaterialEditingLibrary::ConnectMaterialProperty(Base, TEXT(""), MP_BaseColor);
		UMaterialEditingLibrary::ConnectMaterialProperty(Alpha, TEXT(""), MP_OpacityMask);
		UMaterialEditingLibrary::ConnectMaterialProperty(Alpha, TEXT(""), MP_Opacity);
		UMaterialEditingLibrary::ConnectMaterialProperty(Normal, TEXT(""), MP_Normal);
		UMaterialEditingLibrary::ConnectMaterialProperty(Metal, TEXT(""), MP_Metallic);
		UMaterialEditingLibrary::ConnectMaterialProperty(Rough, TEXT(""), MP_Roughness);
		UMaterialEditingLibrary::ConnectMaterialProperty(Occlusion, TEXT(""), MP_AmbientOcclusion);
		UMaterialEditingLibrary::ConnectMaterialProperty(Emissive, TEXT(""), MP_EmissiveColor);
		UMaterialEditingLibrary::ConnectMaterialProperty(Through, TEXT(""), MP_SubsurfaceColor);
		UMaterialEditingLibrary::RecompileMaterial(M);
		return M;
	}

	TArray<UMaterialInterface*> Materials(const TSharedPtr<FJsonObject>& Scene, UMaterial* Master, const TMap<FString, UTexture2D*>& Textures)
	{
		TArray<UMaterialInterface*> Out;
		const auto& Defs = Scene->GetArrayField(TEXT("materials"));
		for (int32 I = 0; I < Defs.Num(); ++I)
		{
			const TSharedPtr<FJsonObject> Def = Defs[I]->AsObject();
			auto* MI = NewAsset<UMaterialInstanceConstant>(Root / TEXT("Materials"), FString::Printf(TEXT("MI_%03d"), I));
			MI->SetParentEditorOnly(Master);
			auto Find = [&](const TCHAR* Field) -> UTexture2D*
			{
				FString Name;
				if (!Def->TryGetStringField(Field, Name)) return nullptr;
				UTexture2D* const* Found = Textures.Find(Name);
				return Found ? *Found : nullptr;
			};
			const float Opacity = Def->GetNumberField(TEXT("opacity"));
			const float Cutoff = Def->GetNumberField(TEXT("alpha_cutoff"));
			UMaterialEditingLibrary::SetMaterialInstanceVectorParameterValue(MI, TEXT("BaseColor"), Srgb(Def->GetArrayField(TEXT("base_color"))));
			UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("Opacity"), Opacity);
			if (UTexture2D* Map = Find(TEXT("base_color_texture")))
			{
				UMaterialEditingLibrary::SetMaterialInstanceTextureParameterValue(MI, TEXT("BaseMap"), Map);
				UMaterialEditingLibrary::SetMaterialInstanceStaticSwitchParameterValue(MI, TEXT("HasBaseMap"), true, EMaterialParameterAssociation::GlobalParameter, false);
			}
			if (UTexture2D* Map = Find(TEXT("normal_texture")))
			{
				UMaterialEditingLibrary::SetMaterialInstanceTextureParameterValue(MI, TEXT("NormalMap"), Map);
				UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("NormalScale"), Def->GetNumberField(TEXT("normal_scale")));
				UMaterialEditingLibrary::SetMaterialInstanceStaticSwitchParameterValue(MI, TEXT("HasNormalMap"), true, EMaterialParameterAssociation::GlobalParameter, false);
			}
			if (UTexture2D* Map = Find(TEXT("mask_texture")))
			{
				UMaterialEditingLibrary::SetMaterialInstanceTextureParameterValue(MI, TEXT("MaskMap"), Map);
				UMaterialEditingLibrary::SetMaterialInstanceStaticSwitchParameterValue(MI, TEXT("HasMaskMap"), true, EMaterialParameterAssociation::GlobalParameter, false);
			}
			else
			{
				UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("Metallic"), Def->GetNumberField(TEXT("metalness")));
				UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("Roughness"), Def->GetNumberField(TEXT("roughness")));
			}
			const auto& Glow = Def->GetArrayField(TEXT("emissive"));
			if (Glow[0]->AsNumber() + Glow[1]->AsNumber() + Glow[2]->AsNumber() > 0.0)
			{
				UMaterialEditingLibrary::SetMaterialInstanceVectorParameterValue(MI, TEXT("Emissive"), Srgb(Glow));
				if (UTexture2D* Map = Find(TEXT("emissive_texture")))
				{
					UMaterialEditingLibrary::SetMaterialInstanceTextureParameterValue(MI, TEXT("EmissiveMap"), Map);
					UMaterialEditingLibrary::SetMaterialInstanceStaticSwitchParameterValue(MI, TEXT("HasEmissiveMap"), true, EMaterialParameterAssociation::GlobalParameter, false);
				}
			}
			const auto& Scale = Def->GetArrayField(TEXT("uv_scale"));
			const auto& Offset = Def->GetArrayField(TEXT("uv_offset"));
			UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("ScaleU"), Scale[0]->AsNumber());
			UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("ScaleV"), Scale[1]->AsNumber());
			UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("OffsetU"), Offset[0]->AsNumber());
			UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("OffsetV"), Offset[1]->AsNumber());

			FMaterialInstanceBasePropertyOverrides& Overrides = MI->BasePropertyOverrides;
			if (Cutoff > 0.f)
			{
				Overrides.bOverride_BlendMode = true;
				Overrides.BlendMode = BLEND_Masked;
				Overrides.bOverride_OpacityMaskClipValue = true;
				Overrides.OpacityMaskClipValue = Cutoff;
			}
			if (Opacity < 1.f)
			{
				Overrides.bOverride_BlendMode = true;
				Overrides.BlendMode = BLEND_Translucent;
			}
			if (Def->GetBoolField(TEXT("double_sided")))
			{
				Overrides.bOverride_TwoSided = true;
				Overrides.TwoSided = true;
			}
			const float Translucency = Def->GetNumberField(TEXT("translucency"));
			if (Translucency > 0.f && Opacity >= 1.f)
			{
				// Leaves let light through: Unreal's foliage shading.
				Overrides.bOverride_ShadingModel = true;
				Overrides.ShadingModel = MSM_TwoSidedFoliage;
				UMaterialEditingLibrary::SetMaterialInstanceScalarParameterValue(MI, TEXT("Translucency"), Translucency);
			}
			UMaterialEditingLibrary::UpdateMaterialInstance(MI);
			MI->PostEditChange();
			Out.Add(MI);
		}
		return Out;
	}

	struct FRawMesh
	{
		TArray<uint64> Lods;
		TArray<FVector3f> Positions, Normals;
		TArray<FVector2f> Uvs;
		TArray<uint32> Indices;
	};

	bool ReadMeshes(const FString& Path, TMap<uint64, FRawMesh>& Out)
	{
		TArray<uint8> Bytes;
		if (!FFileHelper::LoadFileToArray(Bytes, *Path)) return false;
		int64 At = 0;
		auto U32 = [&]() { uint32 V; FMemory::Memcpy(&V, Bytes.GetData() + At, 4); At += 4; return V; };
		auto U64 = [&]() { uint64 V; FMemory::Memcpy(&V, Bytes.GetData() + At, 8); At += 8; return V; };
		auto F32 = [&]() { float V; FMemory::Memcpy(&V, Bytes.GetData() + At, 4); At += 4; return V; };
		const uint32 Count = U32();
		for (uint32 I = 0; I < Count; ++I)
		{
			const uint64 Key = U64();
			FRawMesh& Mesh = Out.Add(Key);
			const uint32 Lods = U32();
			for (uint32 L = 0; L < Lods; ++L) Mesh.Lods.Add(U64());
			const uint32 Corners = U32();
			const uint32 Indices = U32();
			const uint32 Flags = U32();
			Mesh.Positions.SetNum(Corners);
			for (uint32 C = 0; C < Corners; ++C) { const float X = F32(), Y = F32(), Z = F32(); Mesh.Positions[C] = ToUnreal(X, Y, Z); }
			Mesh.Normals.SetNum(Corners);
			for (uint32 C = 0; C < Corners; ++C) { const float X = F32(), Y = F32(), Z = F32(); Mesh.Normals[C] = ToUnreal(X, Y, Z); }
			Mesh.Uvs.SetNumZeroed(Corners);
			if (Flags & 1)
			{
				// The engine's (0, 0) is the image's top left, as Unreal's.
				for (uint32 C = 0; C < Corners; ++C) { const float U = F32(), V = F32(); Mesh.Uvs[C] = FVector2f(U, V); }
			}
			if (Flags & 2) At += int64(Corners) * 16; // Unreal makes its own tangents.
			Mesh.Indices.SetNum(Indices);
			for (uint32 T = 0; T < Indices; ++T) Mesh.Indices[T] = U32();
		}
		return At == Bytes.Num();
	}

	/// One level of a model: a polygon group a piece, each piece at that
	/// level (a piece with fewer levels keeps its last).
	void Describe(FMeshDescription& Description, const TArray<uint64>& Pieces, int32 Level, const TMap<uint64, FRawMesh>& Raw, FBox3f& Bounds)
	{
		FStaticMeshAttributes Attributes(Description);
		Attributes.Register();
		auto Positions = Attributes.GetVertexPositions();
		auto Normals = Attributes.GetVertexInstanceNormals();
		auto Uvs = Attributes.GetVertexInstanceUVs();
		auto Slots = Attributes.GetPolygonGroupMaterialSlotNames();
		Uvs.SetNumChannels(1);
		for (int32 P = 0; P < Pieces.Num(); ++P)
		{
			const FRawMesh* Source = &Raw[Pieces[P]];
			if (Level > 0 && Source->Lods.Num() > 0)
			{
				Source = &Raw[Source->Lods[FMath::Min(Level, Source->Lods.Num()) - 1]];
			}
			const FPolygonGroupID Group = Description.CreatePolygonGroup();
			Slots[Group] = FName(*FString::Printf(TEXT("S%d"), P));
			TArray<FVertexInstanceID> Corners;
			Corners.SetNum(Source->Positions.Num());
			for (int32 C = 0; C < Source->Positions.Num(); ++C)
			{
				const FVertexID Vertex = Description.CreateVertex();
				Positions[Vertex] = Source->Positions[C];
				Bounds += Source->Positions[C];
				const FVertexInstanceID Instance = Description.CreateVertexInstance(Vertex);
				Normals[Instance] = Source->Normals[C];
				Uvs.Set(Instance, 0, Source->Uvs[C]);
				Corners[C] = Instance;
			}
			// The change of axes turns the space over, and Unreal's front
			// faces wind the other way round from the engine's: the two
			// cancel, so each triangle keeps its order.
			for (int32 T = 0; T + 2 < Source->Indices.Num(); T += 3)
			{
				const FVertexInstanceID Triangle[3] = {Corners[Source->Indices[T]], Corners[Source->Indices[T + 1]], Corners[Source->Indices[T + 2]]};
				Description.CreateTriangle(Group, Triangle);
			}
		}
	}

	bool Run(const FString& Dump, UWorld*& OutWorld);
}

bool Run(const FString& Dump)
{
	UWorld* World = nullptr;
	return Run(Dump, World);
}

namespace
{
bool Run(const FString& Dump, UWorld*& OutWorld)
{
	const double Started = FPlatformTime::Seconds();
	const TSharedPtr<FJsonObject> Scene = ReadJson(Dump / TEXT("scene.json"));
	const TSharedPtr<FJsonObject> ModelsFile = ReadJson(Dump / TEXT("unreal/models.json"));
	if (!Scene || !ModelsFile) return false;
	const float Stud = ModelsFile->GetNumberField(TEXT("stud"));

	// Textures: which are normal maps, from the materials (each normal map
	// is OpenGL's way up unless its material flips it).
	TMap<FString, bool> NormalFlips;
	for (const auto& Value : Scene->GetArrayField(TEXT("materials")))
	{
		const TSharedPtr<FJsonObject> Def = Value->AsObject();
		FString Name;
		bool bFlip = false;
		if (Def->TryGetStringField(TEXT("normal_texture"), Name))
		{
			Def->TryGetBoolField(TEXT("normal_flip_green"), bFlip);
			NormalFlips.Add(Name, bFlip);
		}
	}
	TMap<FString, UTexture2D*> Textures;
	for (const auto& Value : Scene->GetArrayField(TEXT("textures")))
	{
		const TSharedPtr<FJsonObject> Def = Value->AsObject();
		const FString Name = Def->GetStringField(TEXT("name"));
		const FString Usage = Def->GetStringField(TEXT("usage"));
		const bool* Flip = NormalFlips.Find(Name);
		// Unreal reads normal maps DirectX's way up: OpenGL's need their green turned.
		UTexture2D* Texture = HomesteadImport::Texture(Dump / TEXT("textures") / (Name + TEXT(".png")), TEXT("T_") + Name,
			Usage == TEXT("normal"), Usage == TEXT("mask"), !(Flip && *Flip));
		if (Texture) Textures.Add(Name, Texture);
	}
	UE_LOG(LogHomesteadImport, Display, TEXT("HOMESTEAD_IMPORT %d textures"), Textures.Num());

	UMaterial* Master = MasterMaterial();
	TArray<UMaterialInterface*> Mats = Materials(Scene, Master, Textures);
	UE_LOG(LogHomesteadImport, Display, TEXT("HOMESTEAD_IMPORT %d materials"), Mats.Num());

	// Meshes: a static mesh a model, its LODs the engine's levels, and for
	// foliage each level again without its shadow.
	TMap<uint64, FRawMesh> Raw;
	if (!ReadMeshes(Dump / TEXT("meshes.bin"), Raw))
	{
		UE_LOG(LogHomesteadImport, Error, TEXT("meshes.bin didn't read to its end"));
		return false;
	}
	const auto& ModelDefs = ModelsFile->GetArrayField(TEXT("models"));
	TArray<FHomesteadModel> Models;
	TArray<UStaticMesh*> Meshes;
	for (const auto& Value : ModelDefs)
	{
		const TSharedPtr<FJsonObject> Def = Value->AsObject();
		TArray<uint64> Pieces;
		TArray<int32> PieceMaterials;
		int32 Levels = 1;
		for (const auto& PieceValue : Def->GetArrayField(TEXT("pieces")))
		{
			const TSharedPtr<FJsonObject> Piece = PieceValue->AsObject();
			const uint64 Key = FParse::HexNumber64(*Piece->GetStringField(TEXT("mesh")));
			Pieces.Add(Key);
			PieceMaterials.Add(Piece->GetIntegerField(TEXT("material")));
			Levels = FMath::Max(Levels, 1 + Raw[Key].Lods.Num());
		}
		// The engine's levels: its own mesh and up to three simpler copies
		// (a plant's far cut-out copy since 2026-12), each twice for foliage:
		// 8, Unreal's MAX_STATIC_MESH_LODS.
		Levels = FMath::Min(Levels, 4);
		FHomesteadModel Model;
		Model.Levels = Levels;
		Model.bFoliage = Def->GetBoolField(TEXT("foliage"));
		Model.CullOverRadius = Def->GetNumberField(TEXT("cull_over_radius"));
		const int32 Copies = Model.bFoliage ? 2 : 1;

		UStaticMesh* Mesh = NewAsset<UStaticMesh>(Root / TEXT("Meshes"), TEXT("SM_") + Def->GetStringField(TEXT("name")));
		FMeshNaniteSettings Nanite = Mesh->GetNaniteSettings();
		Nanite.bEnabled = false;
		Mesh->SetNaniteSettings(Nanite);
		Mesh->SetAutoComputeLODScreenSize(false);
		Mesh->SetLightMapCoordinateIndex(0);
		Mesh->SetLightMapResolution(4);
		for (int32 P = 0; P < Pieces.Num(); ++P)
		{
			const FName Slot(*FString::Printf(TEXT("S%d"), P));
			Mesh->GetStaticMaterials().Add(FStaticMaterial(Mats[PieceMaterials[P]], Slot, Slot));
		}
		TArray<float> Sizes;
		AHomesteadWorld::ScreenSizes(Model, 36.f, Sizes);
		Mesh->SetNumSourceModels(Levels * Copies);
		FBox3f Bounds(ForceInit);
		for (int32 Lod = 0; Lod < Levels * Copies; ++Lod)
		{
			FStaticMeshSourceModel& Source = Mesh->GetSourceModel(Lod);
			Source.BuildSettings.bRecomputeNormals = false;
			Source.BuildSettings.bRecomputeTangents = true;
			Source.BuildSettings.bUseMikkTSpace = true;
			Source.BuildSettings.bGenerateLightmapUVs = false;
			Source.BuildSettings.bRemoveDegenerates = false;
			Source.BuildSettings.bBuildReversedIndexBuffer = false;
			// Distance fields (and Lumen's cards, built with them) only for the
			// ray traced build (setup.sh rt): Lumen's surface cache needs them.
			Source.BuildSettings.DistanceFieldResolutionScale = RayTracedBuild() ? 1.f : 0.f;
			Source.ScreenSize = Sizes[Lod];
			FMeshDescription* Description = Mesh->CreateMeshDescription(Lod);
			Describe(*Description, Pieces, Lod / Copies, Raw, Bounds);
			Mesh->CommitMeshDescription(Lod);
			for (int32 P = 0; P < Pieces.Num(); ++P)
			{
				FMeshSectionInfo Info(P);
				Info.bCastShadow = Lod % Copies == 0;
				Mesh->GetSectionInfoMap().Set(Lod, P, Info);
			}
		}
		Mesh->GetOriginalSectionInfoMap().CopyFrom(Mesh->GetSectionInfoMap());
		// The engine's sphere is the unit box's (the item's size), whatever
		// its mesh: Unreal's instances pick levels by their box's half
		// diagonal, so the box is made the unit box, or more where the mesh
		// is larger.
		Mesh->SetPositiveBoundsExtension(FVector(FVector3f(0.5f) - Bounds.Max).ComponentMax(FVector::ZeroVector));
		Mesh->SetNegativeBoundsExtension(FVector(Bounds.Min + FVector3f(0.5f)).ComponentMax(FVector::ZeroVector));
		Model.Mesh = Mesh;
		Models.Add(Model);
		Meshes.Add(Mesh);
	}
	UStaticMesh::BatchBuild(Meshes);
	for (UStaticMesh* Mesh : Meshes)
	{
		Mesh->CalculateExtendedBounds();
		Mesh->MarkPackageDirty();
	}
	UE_LOG(LogHomesteadImport, Display, TEXT("HOMESTEAD_IMPORT %d meshes built, %.0f s"), Meshes.Num(), FPlatformTime::Seconds() - Started);

	// The level.
	UWorld* World = UEditorLoadingAndSavingUtils::NewBlankMap(false);
	OutWorld = World;
	World->GetWorldSettings()->DefaultGameMode = AHomesteadGameMode::StaticClass();

	AHomesteadWorld* Homestead = World->SpawnActor<AHomesteadWorld>();
	Homestead->SetActorLabel(TEXT("Homestead"));
	Homestead->Models = Models;
	{
		TArray<uint8> Bytes;
		FFileHelper::LoadFileToArray(Bytes, *(Dump / TEXT("unreal/instances.bin")));
		uint32 Count = 0;
		FMemory::Memcpy(&Count, Bytes.GetData(), 4);
		struct FRow { uint32 Model; float Place[3], X[3], Y[3], Z[3], Size[3], Cull; uint32 Casts; };
		static_assert(sizeof(FRow) == 72);
		// A model's instances grouped by whether they cast a shadow and by
		// their cull distance, to 5%: a component each.
		TMap<TTuple<uint32, bool, int32>, TArray<int32>> Groups;
		const FRow* Rows = reinterpret_cast<const FRow*>(Bytes.GetData() + 4);
		for (uint32 I = 0; I < Count; ++I)
		{
			const FRow& Row = Rows[I];
			const int32 Bucket = Row.Cull > 0.f ? FMath::RoundToInt(FMath::Loge(Row.Cull) / FMath::Loge(1.05f)) : -1;
			Groups.FindOrAdd(MakeTuple(Row.Model, Row.Casts != 0, Bucket)).Add(I);
		}
		int32 Index = 0;
		for (const auto& Group : Groups)
		{
			const uint32 Model = Group.Key.Get<0>();
			auto* Part = NewObject<UInstancedStaticMeshComponent>(Homestead, *FString::Printf(TEXT("Part%04d"), Index++));
			Part->SetStaticMesh(Models[Model].Mesh);
			Part->SetMobility(EComponentMobility::Static);
			Part->SetCastShadow(Group.Key.Get<1>());
			Part->bUseGpuLodSelection = true;
			Part->bAffectDistanceFieldLighting = RayTracedBuild();
			Part->SetCollisionEnabled(ECollisionEnabled::NoCollision);
			Part->bEvaluateWorldPositionOffset = false;
			double Cull = 0.0;
			TArray<FTransform> Transforms;
			for (int32 I : Group.Value)
			{
				const FRow& Row = Rows[I];
				const FMatrix Turn(FVector(Row.X[0], Row.X[1], Row.X[2]), FVector(Row.Y[0], Row.Y[1], Row.Y[2]),
					FVector(Row.Z[0], Row.Z[1], Row.Z[2]), FVector::ZeroVector);
				Transforms.Add(FTransform(FQuat(Turn), FVector(Row.Place[0], Row.Place[1], Row.Place[2]),
					FVector(Row.Size[0], Row.Size[1], Row.Size[2])));
				Cull += Row.Cull;
			}
			Cull /= Group.Value.Num();
			if (Cull > 0.0)
			{
				// Gone past the cull distance, fading over its last tenth.
				Part->InstanceStartCullDistance = FMath::RoundToInt(Cull * 0.9);
				Part->InstanceEndCullDistance = FMath::RoundToInt(Cull);
			}
			Part->SetupAttachment(Homestead->GetRootComponent());
			Homestead->AddInstanceComponent(Part);
			Part->RegisterComponent();
			Part->AddInstances(Transforms, false, true);
			Homestead->Instances += Transforms.Num();
		}
		UE_LOG(LogHomesteadImport, Display, TEXT("HOMESTEAD_IMPORT %d instances in %d components"), Homestead->Instances, Groups.Num());
	}

	// The two terrains: Unreal's landscape from the same heights and weights.
	ULandscapeEditorSubsystem* Landscapes = GEditor->GetEditorSubsystem<ULandscapeEditorSubsystem>();
	TArray<FString> TerrainNames;
	{
		FString Text;
		FFileHelper::LoadFileToString(Text, *(Dump / TEXT("unreal/terrain/terrains.json")));
		TArray<TSharedPtr<FJsonValue>> Names;
		FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text), Names);
		for (const auto& Name : Names) TerrainNames.Add(Name->AsString());
	}
	TMap<FName, ULandscapeLayerInfoObject*> LayerInfos;
	for (const FString& TerrainName : TerrainNames)
	{
		const FString Folder = Dump / TEXT("unreal/terrain");
		const TSharedPtr<FJsonObject> Def = ReadJson(Folder / (TerrainName + TEXT(".json")));
		const auto& Scale = Def->GetArrayField(TEXT("scale"));
		const auto& Centre = Def->GetArrayField(TEXT("centre"));
		const auto& Layers = Def->GetArrayField(TEXT("layers"));
		const int32 Components = Def->GetIntegerField(TEXT("components"));

		// The material: the layers mixed by their painted weights.
		UMaterial* M = NewAsset<UMaterial>(Root / TEXT("Terrain"), TEXT("M_") + TerrainName);
		auto* Position = Expression<UMaterialExpressionWorldPosition>(M, -2000, 0);
		auto* Plane = Expression<UMaterialExpressionComponentMask>(M, -1800, 0);
		Plane->R = true;
		Plane->G = true;
		Plane->Input.Connect(0, Position);
		auto* ColorBlend = Expression<UMaterialExpressionLandscapeLayerBlend>(M, -300, -200);
		auto* NormalBlend = Expression<UMaterialExpressionLandscapeLayerBlend>(M, -300, 200);
		auto* SurfaceBlend = Expression<UMaterialExpressionLandscapeLayerBlend>(M, -300, 600);
		int32 Y = 0;
		for (const auto& LayerValue : Layers)
		{
			const TSharedPtr<FJsonObject> Layer = LayerValue->AsObject();
			const FName LayerName(*Layer->GetStringField(TEXT("name")));
			const FString Stem = Layer->GetStringField(TEXT("textures"));
			auto Image = [&](const FString& Suffix, const FString& Ext, bool bNormal, bool bMask) -> UTexture2D*
			{
				const FString Name = TEXT("T_") + Stem + TEXT("_") + Suffix;
				if (UTexture2D** Found = Textures.Find(Name)) return *Found;
				UTexture2D* Made = HomesteadImport::Texture(Dump / TEXT("terrain") / (Stem + TEXT("_") + Suffix + Ext), Name, bNormal, bMask, true);
				Textures.Add(Name, Made);
				return Made;
			};
			UTexture2D* Color = Image(TEXT("color"), TEXT(".jpg"), false, false);
			UTexture2D* NormalMap = Image(TEXT("normal"), TEXT(".jpg"), true, false);
			UTexture2D* Mask = Image(TEXT("mask"), TEXT(".png"), false, true);
			// Tiled by the layer's size in studs, across the world.
			auto* Tile = Expression<UMaterialExpressionConstant>(M, -1800, Y + 100);
			Tile->R = Layer->GetNumberField(TEXT("tile_size")) * Stud;
			auto* UV = Binary<UMaterialExpressionDivide>(M, Plane, 0, Tile, 0, -1600, Y);
			auto Sample = [&](UTexture2D* Texture, EMaterialSamplerType Type, int32 Offset)
			{
				auto* E = Expression<UMaterialExpressionTextureSample>(M, -1300, Y + Offset);
				E->Texture = Texture;
				E->SamplerType = Type;
				// Shared samplers: seven layers of three maps is more than 16.
				E->SamplerSource = SSM_Wrap_WorldGroupSettings;
				E->Coordinates.Connect(0, UV);
				return E;
			};
			auto* ColorSample = Sample(Color, SAMPLERTYPE_Color, 0);
			auto* NormalSample = Sample(NormalMap, SAMPLERTYPE_Normal, 150);
			auto* MaskSample = Sample(Mask, SAMPLERTYPE_LinearColor, 300);
			auto* Tint = Expression<UMaterialExpressionConstant3Vector>(M, -1100, Y);
			const auto& TintColor = Layer->GetArrayField(TEXT("color"));
			Tint->Constant = FLinearColor(TintColor[0]->AsNumber(), TintColor[1]->AsNumber(), TintColor[2]->AsNumber());
			auto* Tinted = Binary<UMaterialExpressionMultiply>(M, ColorSample, 0, Tint, 0, -900, Y);
			const float Strength = Layer->GetNumberField(TEXT("normal_strength"));
			auto* StrengthVector = Expression<UMaterialExpressionConstant3Vector>(M, -1100, Y + 150);
			StrengthVector->Constant = FLinearColor(Strength, Strength, 1.f);
			auto* Bent = Binary<UMaterialExpressionMultiply>(M, NormalSample, 0, StrengthVector, 0, -900, Y + 150);
			// Roughness and occlusion, mixed together.
			auto* Smooth = Expression<UMaterialExpressionOneMinus>(M, -1100, Y + 300);
			Smooth->Input.Connect(4, MaskSample);
			auto* Surface = Binary<UMaterialExpressionAppendVector>(M, Smooth, 0, MaskSample, 2, -900, Y + 300);
			for (auto [Blend, Input] : {TPair<UMaterialExpressionLandscapeLayerBlend*, UMaterialExpression*>(ColorBlend, Tinted),
					 TPair<UMaterialExpressionLandscapeLayerBlend*, UMaterialExpression*>(NormalBlend, Bent),
					 TPair<UMaterialExpressionLandscapeLayerBlend*, UMaterialExpression*>(SurfaceBlend, Surface)})
			{
				FLayerBlendInput& In = Blend->Layers.AddDefaulted_GetRef();
				In.LayerName = LayerName;
				In.BlendType = LB_WeightBlend;
				In.LayerInput.Connect(0, Input);
			}
			if (!LayerInfos.Contains(LayerName))
			{
				ULandscapeLayerInfoObject* Info = Landscapes->CreateTargetLayerInfo(LayerName, Root / TEXT("Terrain"));
				Info->SetBlendMethod(ELandscapeTargetLayerBlendMethod::FinalWeightBlending);
				LayerInfos.Add(LayerName, Info);
			}
			Y += 500;
		}
		auto* Roughness = Expression<UMaterialExpressionComponentMask>(M, 0, 600);
		Roughness->R = true;
		Roughness->Input.Connect(0, SurfaceBlend);
		auto* Occlusion = Expression<UMaterialExpressionComponentMask>(M, 0, 700);
		Occlusion->G = true;
		Occlusion->Input.Connect(0, SurfaceBlend);
		UMaterialEditingLibrary::ConnectMaterialProperty(ColorBlend, TEXT(""), MP_BaseColor);
		UMaterialEditingLibrary::ConnectMaterialProperty(NormalBlend, TEXT(""), MP_Normal);
		UMaterialEditingLibrary::ConnectMaterialProperty(Roughness, TEXT(""), MP_Roughness);
		UMaterialEditingLibrary::ConnectMaterialProperty(Occlusion, TEXT(""), MP_AmbientOcclusion);
		UMaterialEditingLibrary::RecompileMaterial(M);

		const FVector Location(Centre[0]->AsNumber(), Centre[1]->AsNumber(), Centre[2]->AsNumber());
		const FVector LandscapeScale(Scale[0]->AsNumber(), Scale[1]->AsNumber(), Scale[2]->AsNumber());
		ALandscape* Landscape = Landscapes->CreateLandscape(Location, FRotator::ZeroRotator, LandscapeScale,
			FIntPoint(Components, Components), 1, Def->GetIntegerField(TEXT("component_quads")), M);
		if (!Landscape)
		{
			UE_LOG(LogHomesteadImport, Error, TEXT("no landscape for %s"), *TerrainName);
			return false;
		}
		Landscape->SetActorLabel(TerrainName);
		const FName EditLayer = Landscapes->GetEditLayerNames(Landscape)[0];
		auto ReadFloats = [](const FString& Path)
		{
			TArray<uint8> Bytes;
			FFileHelper::LoadFileToArray(Bytes, *Path);
			TArray<float> Values;
			Values.SetNumUninitialized(Bytes.Num() / 4);
			FMemory::Memcpy(Values.GetData(), Bytes.GetData(), Values.Num() * 4);
			return Values;
		};
		TArray<float> Heights = ReadFloats(Folder / (TerrainName + TEXT("-heights.f32")));
		Landscapes->SetHeightmapData(Landscape, EditLayer, TArray<double>(Heights));
		for (int32 L = 0; L < Layers.Num(); ++L)
		{
			const FName LayerName(*Layers[L]->AsObject()->GetStringField(TEXT("name")));
			Landscapes->SetTargetLayerInfo(Landscape, LayerName, LayerInfos[LayerName]);
			Landscapes->SetWeightmapData(Landscape, EditLayer, LayerName, ReadFloats(Folder / FString::Printf(TEXT("%s-%d.f32"), *TerrainName, L)));
		}
		// Merges the edit layers into the textures that are drawn and saved.
		Landscapes->GetHeightmapData(Landscape, NAME_None);
		UE_LOG(LogHomesteadImport, Display, TEXT("HOMESTEAD_IMPORT landscape %s"), *TerrainName);
	}

	// The sun: the dump's direction points at it.
	const TSharedPtr<FJsonObject> SunDef = Scene->GetObjectField(TEXT("sun"));
	const auto& Toward = SunDef->GetArrayField(TEXT("direction"));
	const FVector ToSun = FVector(ToUnreal(Toward[0]->AsNumber(), Toward[1]->AsNumber(), Toward[2]->AsNumber()));
	ADirectionalLight* Sun = World->SpawnActor<ADirectionalLight>(FVector::ZeroVector, (-ToSun).Rotation());
	Sun->SetActorLabel(TEXT("Sun"));
	auto* SunLight = Cast<UDirectionalLightComponent>(Sun->GetLightComponent());
	SunLight->SetMobility(EComponentMobility::Movable);
	SunLight->SetIntensity(100000.f);
	SunLight->SetLightColor(Srgb(SunDef->GetArrayField(TEXT("color"))));
	SunLight->SetAtmosphereSunLight(true);
	SunLight->DynamicShadowCascades = 4;
	SunLight->DynamicShadowDistanceMovableLight = 300.f * Stud;
	SunLight->ContactShadowLength = 0.05f;
	World->SpawnActor<AActor>(ASkyAtmosphere::StaticClass())->SetActorLabel(TEXT("Sky"));
	ASkyLight* Sky = World->SpawnActor<ASkyLight>();
	Sky->SetActorLabel(TEXT("SkyLight"));
	USkyLightComponent* SkyComponent = Sky->GetLightComponent();
	SkyComponent->SetMobility(EComponentMobility::Movable);
	SkyComponent->bRealTimeCapture = true;
	SkyComponent->SetIntensity(2.f);
	AExponentialHeightFog* Fog = World->SpawnActor<AExponentialHeightFog>(FVector(0.0, 0.0, -130.0 * Stud), FRotator::ZeroRotator);
	Fog->SetActorLabel(TEXT("Fog"));
	UExponentialHeightFogComponent* FogComponent = Fog->GetComponent();
	// The engine's density a stud, and its falloff over 50 studs.
	FogComponent->SetFogDensity(0.0015f / Stud * 1000.f);
	FogComponent->SetFogHeightFalloff(1000.f / (50.f * Stud));
	FogComponent->SetVolumetricFog(true);
	FogComponent->VolumetricFogDistance = 300.f * Stud;
	FogComponent->VolumetricFogScatteringDistribution = 0.6f;
	AVolumetricCloud* Clouds = World->SpawnActor<AVolumetricCloud>();
	Clouds->SetActorLabel(TEXT("Clouds"));
	if (UMaterialInterface* CloudMaterial = LoadObject<UMaterialInterface>(nullptr,
			TEXT("/Engine/EngineSky/VolumetricClouds/m_SimpleVolumetricCloud_Inst.m_SimpleVolumetricCloud_Inst")))
	{
		Clouds->FindComponentByClass<UVolumetricCloudComponent>()->SetMaterial(CloudMaterial);
	}

	// The look: what the engine's Ultra draws for this world, without
	// ray tracing or real-time GI.
	APostProcessVolume* Look = World->SpawnActor<APostProcessVolume>();
	Look->SetActorLabel(TEXT("Look"));
	Look->bUnbound = true;
	FPostProcessSettings& S = Look->Settings;
	S.bOverride_AutoExposureMethod = true;
	S.AutoExposureMethod = AEM_Manual;
	S.bOverride_AutoExposureApplyPhysicalCameraExposure = true;
	S.AutoExposureApplyPhysicalCameraExposure = false;
	S.bOverride_AutoExposureBias = true;
	// The exposure and the sky light's strength set by the pictures' mean
	// brightness against the engine's own of the same views (README.md,
	// "The look"), as the Unity port's were.
	S.AutoExposureBias = -14.2f;
	S.bOverride_BloomIntensity = true;
	S.BloomIntensity = 0.2f;
	S.bOverride_BloomThreshold = true;
	S.BloomThreshold = 1.2f;
	S.bOverride_VignetteIntensity = true;
	S.VignetteIntensity = 0.2f;
	S.bOverride_ColorContrast = true;
	S.ColorContrast = FVector4(1.04, 1.04, 1.04, 1.0);
	S.bOverride_ColorSaturation = true;
	S.ColorSaturation = FVector4(0.94, 0.94, 0.94, 1.0);
	S.bOverride_ColorGain = true;
	S.ColorGain = FVector4(1.0, 0.985, 0.95, 1.0);
	S.bOverride_MotionBlurAmount = true;
	S.MotionBlurAmount = 0.f;
	S.bOverride_DynamicGlobalIlluminationMethod = true;
	S.DynamicGlobalIlluminationMethod = EDynamicGlobalIlluminationMethod::None;
	S.bOverride_ReflectionMethod = true;
	S.ReflectionMethod = EReflectionMethod::ScreenSpace;
	S.bOverride_AmbientOcclusionIntensity = true;
	S.AmbientOcclusionIntensity = 0.6f;
	S.bOverride_DepthOfFieldFocalDistance = true;
	S.DepthOfFieldFocalDistance = 0.f;

	ACameraActor* Camera = World->SpawnActor<ACameraActor>();
	Camera->SetActorLabel(TEXT("Camera"));
	Camera->GetCameraComponent()->bConstrainAspectRatio = false;

	AHomesteadBench* Bench = World->SpawnActor<AHomesteadBench>();
	Bench->SetActorLabel(TEXT("Bench"));
	Bench->World = Homestead;
	Bench->View = Camera;
	Bench->Look = Look;
	Bench->Sun = Sun;
	Bench->SkyLight = Sky;
	Bench->Fog = Fog;
	Bench->Clouds = Clouds;
	Bench->Stud = Stud;
	Bench->SunToward = FVector3f(Toward[0]->AsNumber(), Toward[1]->AsNumber(), Toward[2]->AsNumber());
	{
		FString Csv;
		FFileHelper::LoadFileToString(Csv, *(Dump / TEXT("tour.csv")));
		TArray<FString> Lines;
		Csv.ParseIntoArrayLines(Lines);
		for (int32 I = 1; I < Lines.Num(); ++I)
		{
			TArray<FString> C;
			Lines[I].ParseIntoArray(C, TEXT(","));
			if (C.Num() < 9) continue;
			FHomesteadPose& Pose = Bench->Track.AddDefaulted_GetRef();
			Pose.Position = FVector3f(FCString::Atof(*C[2]), FCString::Atof(*C[3]), FCString::Atof(*C[4]));
			Pose.Pitch = FCString::Atof(*C[5]);
			Pose.Yaw = FCString::Atof(*C[6]);
			Pose.Fov = FCString::Atof(*C[8]);
		}
	}

	FAssetCompilingManager::Get().FinishAllCompilation();
	UEditorLoadingAndSavingUtils::SaveMap(World, Root / TEXT("Homestead"));
	UEditorLoadingAndSavingUtils::SaveDirtyPackages(true, true);
	UE_LOG(LogHomesteadImport, Display, TEXT("HOMESTEAD_IMPORT done in %.0f s"), FPlatformTime::Seconds() - Started);
	return true;
}
}
}
