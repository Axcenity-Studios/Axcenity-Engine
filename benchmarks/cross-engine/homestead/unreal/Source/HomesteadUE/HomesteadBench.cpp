#include "HomesteadBench.h"

#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/VolumetricCloudComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/Engine.h"
#include "Engine/ExponentialHeightFog.h"
#include "Engine/GameViewportClient.h"
#include "Engine/PostProcessVolume.h"
#include "Engine/SkyLight.h"
#include "Engine/Canvas.h"
#include "EngineUtils.h"
#include "HAL/IConsoleManager.h"
#include "HighResScreenshot.h"
#include "HomesteadWorld.h"
#include "Misc/App.h"
#include "Misc/CommandLine.h"
#include "Misc/CoreDelegates.h"
#include "Misc/EngineVersion.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "RHI.h"
#include "RHIStats.h"
#include "DynamicRHI.h"
#include "ShowFlags.h"
#include "UnrealClient.h"
#include "UObject/UnrealType.h"
#include "Kismet/GameplayStatics.h"
#include "GameFramework/PlayerController.h"

namespace
{
	/// How each of the tour's shots is focused, from the project's script:
	/// from, to, distance and sharp range (studs), blur in front and behind.
	struct FLens { float From, To, Distance, Range, Near, Far; };
	const FLens Lenses[] = {
		{11.02f, 20.02f, 9.5f, 4.f, 0.5f, 0.9f},
		{20.02f, 30.02f, 16.f, 7.f, 0.4f, 0.6f},
		{30.02f, 40.02f, 20.f, 10.f, 0.3f, 0.5f},
	};

	/// The tour's fades (start, end, from, to), from its sequence file.
	const float Fades[][4] = {
		{0.f, 2.5f, 1.f, 0.f}, {19.4f, 20.f, 0.f, 1.f}, {20.f, 20.6f, 1.f, 0.f}, {40.f, 40.6f, 1.f, 0.f},
		{49.4f, 50.f, 0.f, 1.f}, {50.f, 50.6f, 1.f, 0.f}, {61.2f, 62.f, 0.f, 1.f},
	};
	constexpr float Letterbox = 0.105f;
	constexpr float LetterboxRamp = 1.5f;

	AHomesteadBench* Running = nullptr;

	/// What a run asked for that this build doesn't have (console variables,
	/// light properties, -hs-set names), reported in the result's JSON: a
	/// Shipping build writes no log, so UE_LOG's warnings can't be read.
	TArray<FString> Missing;

	bool Arg(const TCHAR* Name, FString& Out)
	{
		return FParse::Value(FCommandLine::Get(), Name, Out, /*bShouldStopOnSeparator*/ false);
	}

	void Console(const TCHAR* Name, float Value)
	{
		if (IConsoleVariable* Variable = IConsoleManager::Get().FindConsoleVariable(Name))
		{
			Variable->Set(Value, ECVF_SetByCode);
		}
		else
		{
			UE_LOG(LogTemp, Warning, TEXT("HOMESTEAD no console variable %s"), Name);
			Missing.AddUnique(FString(Name));
		}
	}

	/// Sets a console variable from text (an int, a float or a word), as
	/// `-hs-cvars` gives it. Returns whether the variable exists.
	bool ConsoleText(const FString& Name, const FString& Value)
	{
		if (IConsoleVariable* Variable = IConsoleManager::Get().FindConsoleVariable(*Name))
		{
			Variable->Set(*Value, ECVF_SetByCode);
			return true;
		}
		UE_LOG(LogTemp, Warning, TEXT("HOMESTEAD no console variable %s"), *Name);
		Missing.AddUnique(Name);
		return false;
	}

	/// The console variables every result reports, so a run says which ray
	/// traced effects were live and not only which were asked for
	/// (results.md, "Ray tracing against Unreal Engine 5.9").
	const TCHAR* Reported[] = {
		TEXT("r.RayTracing"), TEXT("r.RayTracing.Enable"), TEXT("r.RayTracing.Shadows"),
		TEXT("r.RayTracing.Shadows.SamplesPerPixel"), TEXT("r.RayTracing.AmbientOcclusion"),
		TEXT("r.RayTracing.AmbientOcclusion.SamplesPerPixel"), TEXT("r.RayTracing.Culling"),
		TEXT("r.RayTracing.Culling.Radius"), TEXT("r.Lumen.HardwareRayTracing"),
		TEXT("r.Lumen.HardwareRayTracing.LightingMode"), TEXT("r.Lumen.Reflections.HardwareRayTracing"),
		TEXT("r.Lumen.ScreenProbeGather.HardwareRayTracing"), TEXT("r.Lumen.TraceMeshSDFs"),
		TEXT("r.Lumen.Reflections.MaxRoughnessToTrace"), TEXT("r.DynamicGlobalIlluminationMethod"),
		TEXT("r.ReflectionMethod"), TEXT("r.GenerateMeshDistanceFields"), TEXT("r.Shadow.Denoiser"),
		TEXT("r.AmbientOcclusion.Denoiser"), TEXT("r.ScreenPercentage"), TEXT("r.AntiAliasingMethod"),
	};

	/// Sets a light's number property by name (`SamplesPerPixel`,
	/// `LightSourceAngle`), so a property this engine version lacks is
	/// reported rather than failing the build.
	void LightProperty(ULightComponent* Light, const TCHAR* Name, float Value)
	{
		if (!Light) return;
		if (FIntProperty* Int = FindFProperty<FIntProperty>(Light->GetClass(), Name))
		{
			Int->SetPropertyValue_InContainer(Light, FMath::RoundToInt(Value));
		}
		else if (FFloatProperty* Float = FindFProperty<FFloatProperty>(Light->GetClass(), Name))
		{
			Float->SetPropertyValue_InContainer(Light, Value);
		}
		else
		{
			UE_LOG(LogTemp, Warning, TEXT("HOMESTEAD no light property %s"), Name);
			Missing.AddUnique(FString(TEXT("light.")) + Name);
			return;
		}
		Light->MarkRenderStateDirty();
	}

	/// Sets a post process setting by name (a bool, an int or a float), so
	/// one this engine version lacks (5.9 marks ray traced AO's deprecated)
	/// is reported rather than failing the build.
	void PostProperty(FPostProcessSettings& Settings, const TCHAR* Name, float Value)
	{
		UScriptStruct* Struct = FPostProcessSettings::StaticStruct();
		if (FBoolProperty* Bool = FindFProperty<FBoolProperty>(Struct, Name))
		{
			Bool->SetPropertyValue_InContainer(&Settings, Value != 0.f);
		}
		else if (FIntProperty* Int = FindFProperty<FIntProperty>(Struct, Name))
		{
			Int->SetPropertyValue_InContainer(&Settings, FMath::RoundToInt(Value));
		}
		else if (FFloatProperty* Float = FindFProperty<FFloatProperty>(Struct, Name))
		{
			Float->SetPropertyValue_InContainer(&Settings, Value);
		}
		else if (FDoubleProperty* Double = FindFProperty<FDoubleProperty>(Struct, Name))
		{
			Double->SetPropertyValue_InContainer(&Settings, Value);
		}
		else
		{
			UE_LOG(LogTemp, Warning, TEXT("HOMESTEAD no post process setting %s"), Name);
			Missing.AddUnique(FString(TEXT("post.")) + Name);
		}
	}

	/// The engine's (x, y, z) in Unreal's space: (-z, x, y).
	FVector ToUnreal(const FVector3f& V) { return FVector(-V.Z, V.X, V.Y); }
}

AHomesteadBench::AHomesteadBench()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.TickGroup = TG_PrePhysics;
}

void AHomesteadBench::BeginPlay()
{
	Super::BeginPlay();
	Running = this;
	LoadMs = (FPlatformTime::Seconds() - GStartTime) * 1000.0;

	FString Text;
	OutPath = Arg(TEXT("-hs-out="), Text) ? Text : FPaths::ProjectSavedDir() / TEXT("homestead-result.json");
	if (Arg(TEXT("-hs-shot="), Text)) ShotPath = Text;
	if (Arg(TEXT("-hs-frames="), Text)) Frames = FCString::Atoi(*Text);
	if (Arg(TEXT("-hs-warmup="), Text)) Warmup = FCString::Atoi(*Text);
	// The project's own start view, unless a view is given.
	Still.Position = FVector3f(-5.f, 5.26f, 72.f);
	Still.Pitch = 0.24f;
	Still.Yaw = -5.55f;
	Still.Fov = 36.f;
	if (Arg(TEXT("-hs-view="), Text))
	{
		TArray<FString> V;
		Text.ParseIntoArray(V, TEXT(","));
		if (V.Num() >= 6)
		{
			Still.Position = FVector3f(FCString::Atof(*V[0]), FCString::Atof(*V[1]), FCString::Atof(*V[2]));
			Still.Pitch = FCString::Atof(*V[3]);
			Still.Yaw = FCString::Atof(*V[4]);
			Still.Fov = FCString::Atof(*V[5]);
		}
	}
	if (Arg(TEXT("-hs-tour="), Text))
	{
		bTour = true;
		Frames = FMath::Min(FMath::RoundToInt(FCString::Atof(*Text) * 60.f), Track.Num());
	}
	Starts.Reserve(Frames + 1);

	// As fast as it goes, each frame a sixtieth of a second of game time.
	Console(TEXT("r.VSync"), 0.f);
	Console(TEXT("t.MaxFPS"), 0.f);
	FApp::SetUseFixedTimeStep(true);
	FApp::SetFixedDeltaTime(1.0 / 60.0);
	if (GEngine)
	{
		GEngine->bSmoothFrameRate = false;
		GEngine->bUseFixedFrameRate = false;
	}

	if (Sun)
	{
		// Light travels along the light's X axis: away from the sun.
		Sun->SetActorRotation(FRotationMatrix::MakeFromX(-ToUnreal(SunToward)).Rotator());
	}
	if (APlayerController* Controller = UGameplayStatics::GetPlayerController(this, 0))
	{
		Controller->SetViewTarget(View);
	}
	if (Arg(TEXT("-hs-set="), Text))
	{
		SetText = Text;
		Set(Text);
	}
	// Any console variables, as `name=value;name=value`: the ray traced
	// configurations (run.py's UNREAL_CONFIGS) are made of these.
	if (Arg(TEXT("-hs-cvars="), Text))
	{
		CvarText = Text;
		TArray<FString> Pairs;
		Text.ParseIntoArray(Pairs, TEXT(";"));
		for (const FString& Pair : Pairs)
		{
			FString Name, Value;
			if (Pair.Split(TEXT("="), &Name, &Value)) ConsoleText(Name.TrimStartAndEnd(), Value.TrimStartAndEnd());
		}
	}
	Place(bTour && Track.Num() > 0 ? Track[0] : Still);
	BeginFrameHandle = FCoreDelegates::OnBeginFrame.AddUObject(this, &AHomesteadBench::BeginFrame);
}

void AHomesteadBench::EndPlay(const EEndPlayReason::Type Reason)
{
	FCoreDelegates::OnBeginFrame.Remove(BeginFrameHandle);
	if (Running == this) Running = nullptr;
	Super::EndPlay(Reason);
}

void AHomesteadBench::BeginFrame()
{
	if (bMeasuring && Starts.Num() <= Frames)
	{
		Starts.Add(FPlatformTime::Seconds());
	}
}

void AHomesteadBench::Place(const FHomesteadPose& Pose)
{
	if (!View) return;
	const float Pitch = FMath::DegreesToRadians(FMath::Clamp(Pose.Pitch, -89.f, 89.f));
	const float Yaw = FMath::DegreesToRadians(Pose.Yaw);
	const FVector3f Ahead(-FMath::Sin(Yaw) * FMath::Cos(Pitch), FMath::Sin(Pitch), -FMath::Cos(Yaw) * FMath::Cos(Pitch));
	View->SetActorLocationAndRotation(ToUnreal(Pose.Position) * Stud, FRotationMatrix::MakeFromX(ToUnreal(Ahead)).Rotator());
	// Unreal's camera keeps its horizontal field of view; the engine's is vertical.
	FVector2D Size(1920.0, 1080.0);
	if (GEngine && GEngine->GameViewport) GEngine->GameViewport->GetViewportSize(Size);
	const double Aspect = Size.Y > 0.0 ? Size.X / Size.Y : 16.0 / 9.0;
	const double Horizontal = 2.0 * FMath::Atan(FMath::Tan(FMath::DegreesToRadians(Pose.Fov) * 0.5) * Aspect);
	View->GetCameraComponent()->SetFieldOfView(FMath::RadiansToDegrees(Horizontal));
	if (World) World->BakeLods(Pose.Fov);
}

void AHomesteadBench::Focus(float Seconds)
{
	if (!Look) return;
	FPostProcessSettings& Settings = Look->Settings;
	Settings.bOverride_DepthOfFieldFocalDistance = true;
	Settings.bOverride_DepthOfFieldFstop = true;
	for (const FLens& Lens : Lenses)
	{
		if (Seconds >= Lens.From && Seconds < Lens.To)
		{
			Settings.DepthOfFieldFocalDistance = Lens.Distance * Stud;
			// A narrower aperture for a shallower blur.
			Settings.DepthOfFieldFstop = 2.8f / FMath::Max(Lens.Near, Lens.Far);
			return;
		}
	}
	Settings.DepthOfFieldFocalDistance = 0.f;
}

/// Changes the look for one run, as the Unity port's -hs-set: ev (the
/// exposure, as EV100), sun (lux), sky (the sky light's intensity), fog
/// (density), volfog, clouds, shadows, contact, ssr (each 0 or 1),
/// shadowdistance (studs), ao (intensity, 0 off), bloom, aa (0 none, 1
/// temporal, 2 TSR), sx, sy, sz (the direction to the sun, in the
/// engine's space), gi (0 none, 1 Lumen) and refl (0 none, 1 Lumen, 2
/// screen space): the look volume sets both methods, so a console variable
/// alone doesn't change them, rtspp (the sun's ray traced shadow rays a
/// pixel), sunangle (the sun's width in degrees, its soft shadows') and
/// rtao (ray traced AO's rays a pixel, 0 off: the look volume's setting,
/// to the engine's AO radius, 1.5 studs, at the look's AO intensity; needs
/// r.RayTracing.AmbientOcclusion.Supported in the build and no Lumen GI)
/// and pathtrace (the path tracer, its samples a pixel: a reference
/// picture, not a timed configuration; give -hs-warmup more frames than
/// samples so the shot is taken converged).
void AHomesteadBench::Set(const FString& Settings)
{
	TArray<FString> Pairs;
	Settings.ParseIntoArray(Pairs, TEXT(","));
	for (const FString& Pair : Pairs)
	{
		FString Name, Value;
		if (!Pair.Split(TEXT("="), &Name, &Value)) continue;
		const float V = FCString::Atof(*Value);
		if (Name == TEXT("ev") && Look) { Look->Settings.AutoExposureBias = -V; }
		else if (Name == TEXT("sun") && Sun) { Sun->GetLightComponent()->SetIntensity(V); }
		else if ((Name == TEXT("sx") || Name == TEXT("sy") || Name == TEXT("sz")) && Sun)
		{
			// The direction to the sun in the engine's space, a part at a time.
			FVector3f Toward = SunToward;
			(Name == TEXT("sx") ? Toward.X : Name == TEXT("sy") ? Toward.Y : Toward.Z) = V;
			SunToward = Toward;
			Sun->SetActorRotation(FRotationMatrix::MakeFromX(-ToUnreal(SunToward)).Rotator());
		}
		else if (Name == TEXT("sky") && SkyLight) { SkyLight->GetLightComponent()->SetIntensity(V); }
		else if (Name == TEXT("fog") && Fog) { Fog->GetComponent()->SetFogDensity(V); }
		else if (Name == TEXT("volfog")) { Console(TEXT("r.VolumetricFog"), V); }
		else if (Name == TEXT("clouds") && Clouds) { Clouds->SetActorHiddenInGame(V <= 0.f); }
		else if (Name == TEXT("shadows") && Sun) { Sun->GetLightComponent()->SetCastShadows(V > 0.f); }
		else if (Name == TEXT("shadowdistance") && Sun)
		{
			Cast<UDirectionalLightComponent>(Sun->GetLightComponent())->SetDynamicShadowDistanceMovableLight(V * Stud);
		}
		else if (Name == TEXT("contact")) { Console(TEXT("r.ContactShadows"), V); }
		else if (Name == TEXT("ssr")) { Console(TEXT("r.SSR.Quality"), V > 0.f ? 3.f : 0.f); }
		else if (Name == TEXT("ao") && Look) { Look->Settings.AmbientOcclusionIntensity = V; }
		else if (Name == TEXT("bloom") && Look) { Look->Settings.BloomIntensity = V; }
		else if (Name == TEXT("gi") && Look)
		{
			Look->Settings.DynamicGlobalIlluminationMethod = V >= 1.f ? EDynamicGlobalIlluminationMethod::Lumen : EDynamicGlobalIlluminationMethod::None;
		}
		else if (Name == TEXT("refl") && Look)
		{
			Look->Settings.ReflectionMethod = V >= 2.f ? EReflectionMethod::ScreenSpace
				: V >= 1.f ? EReflectionMethod::Lumen : EReflectionMethod::None;
		}
		else if (Name == TEXT("rtspp") && Sun) { LightProperty(Sun->GetLightComponent(), TEXT("SamplesPerPixel"), V); }
		else if (Name == TEXT("sunangle") && Sun) { LightProperty(Sun->GetLightComponent(), TEXT("LightSourceAngle"), V); }
		else if (Name == TEXT("rtao") && Look)
		{
			FPostProcessSettings& P = Look->Settings;
			PostProperty(P, TEXT("bOverride_RayTracingAO"), 1.f);
			PostProperty(P, TEXT("RayTracingAO"), V > 0.f ? 1.f : 0.f);
			PostProperty(P, TEXT("bOverride_RayTracingAOSamplesPerPixel"), 1.f);
			PostProperty(P, TEXT("RayTracingAOSamplesPerPixel"), FMath::Max(V, 1.f));
			PostProperty(P, TEXT("bOverride_RayTracingAOIntensity"), 1.f);
			PostProperty(P, TEXT("RayTracingAOIntensity"), P.AmbientOcclusionIntensity);
			PostProperty(P, TEXT("bOverride_RayTracingAORadius"), 1.f);
			PostProperty(P, TEXT("RayTracingAORadius"), 1.5f * Stud);
		}
		else if (Name == TEXT("pathtrace"))
		{
			Console(TEXT("r.PathTracing.SamplesPerPixel"), V);
			const int32 Flag = FEngineShowFlags::FindIndexByName(TEXT("PathTracing"));
			if (Flag != INDEX_NONE && GEngine && GEngine->GameViewport)
			{
				GEngine->GameViewport->EngineShowFlags.SetSingleFlag(Flag, V > 0.f);
			}
			else
			{
				Missing.AddUnique(FString(TEXT("showflag.PathTracing")));
			}
		}
		else if (Name == TEXT("aa")) { Console(TEXT("r.AntiAliasingMethod"), V == 2.f ? 4.f : V == 1.f ? 2.f : 0.f); }
		else
		{
			UE_LOG(LogTemp, Warning, TEXT("HOMESTEAD -hs-set: no setting %s"), *Name);
			Missing.AddUnique(FString(TEXT("set.")) + Name);
		}
	}
}

void AHomesteadBench::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	if (bDone) return;
	if (!bMeasuring)
	{
		if (!ShotPath.IsEmpty() && Frame == Warmup - 2)
		{
			FScreenshotRequest::RequestScreenshot(ShotPath, /*bShowUI*/ false, /*bAddFilenameSuffix*/ false);
		}
		if (++Frame >= Warmup)
		{
			bMeasuring = true;
			StartedUnix = (FDateTime::UtcNow() - FDateTime(1970, 1, 1)).GetTotalSeconds();
			Frame = 0;
		}
		return;
	}
	// The frame that has just begun: its camera, and the times of the
	// frames before it (the GPU's is the last one it finished).
	const int32 Index = Starts.Num() - 1;
	if (bTour && Index >= 0 && Index < Track.Num())
	{
		TourTime = Index / 60.f;
		Place(Track[Index]);
		Focus(TourTime);
	}
	if (Index > 0)
	{
		GameThreadMs += FPlatformTime::ToMilliseconds(GGameThreadTime);
		RenderThreadMs += FPlatformTime::ToMilliseconds(GRenderThreadTime);
		RhiThreadMs += FPlatformTime::ToMilliseconds(GRHIThreadTime);
		GpuMs += FPlatformTime::ToMilliseconds(RHIGetGPUFrameCycles(0));
		++Timed;
	}
	if (Starts.Num() > Frames)
	{
		Finish();
	}
}

void AHomesteadBench::Finish()
{
	bDone = true;
	TArray<double> Times;
	for (int32 I = 1; I < Starts.Num(); ++I)
	{
		Times.Add((Starts[I] - Starts[I - 1]) * 1000.0);
	}
	const int32 N = Times.Num();
	TArray<double> Sorted = Times;
	Sorted.Sort();
	double Total = 0.0;
	for (double T : Times) Total += T;
	// The 1% and 0.1% lows: the average rate of the slowest frames.
	auto Low = [&](double Share)
	{
		const int32 Count = FMath::Max(1, FMath::RoundToInt(N * Share));
		double Sum = 0.0;
		for (int32 I = N - Count; I < N; ++I) Sum += Sorted[I];
		return 1000.0 * Count / Sum;
	};
	FIntPoint Drawn(0, 0);
	if (GEngine && GEngine->GameViewport && GEngine->GameViewport->Viewport)
	{
		Drawn = GEngine->GameViewport->Viewport->GetSizeXY();
	}
	FString Json = TEXT("{\n");
	Json += FString::Printf(TEXT(" \"engine\": \"Unreal\", \"version\": \"%s\",\n"), *FEngineVersion::Current().ToString());
	Json += FString::Printf(TEXT(" \"graphics_api\": \"%s\", \"gpu\": \"%s\",\n"), GDynamicRHI ? GDynamicRHI->GetName() : TEXT("?"), *GRHIAdapterName);
	Json += FString::Printf(TEXT(" \"ray_tracing_supported\": %s,\n"), GRHISupportsRayTracing ? TEXT("true") : TEXT("false"));
	Json += FString::Printf(TEXT(" \"drawn_at\": [%d, %d], \"fullscreen\": false,\n"), Drawn.X, Drawn.Y);
	if (Sun)
	{
		ULightComponent* SunLight = Sun->GetLightComponent();
		if (FIntProperty* Spp = FindFProperty<FIntProperty>(SunLight->GetClass(), TEXT("SamplesPerPixel")))
		{
			Json += FString::Printf(TEXT(" \"sun_rays_per_pixel\": %d,\n"), Spp->GetPropertyValue_InContainer(SunLight));
		}
		if (FFloatProperty* Angle = FindFProperty<FFloatProperty>(SunLight->GetClass(), TEXT("LightSourceAngle")))
		{
			Json += FString::Printf(TEXT(" \"sun_angle_degrees\": %.4f,\n"), Angle->GetPropertyValue_InContainer(SunLight));
		}
		const FVector Light = SunLight->GetDirection();
		Json += FString::Printf(TEXT(" \"sun_forward\": [%.3f, %.3f, %.3f],\n"), Light.X, Light.Y, Light.Z);
	}
	Json += FString::Printf(TEXT(" \"instances\": %d, \"load_ms\": %.0f, \"set\": \"%s\", \"cvars_asked\": \"%s\",\n"),
		World ? World->Instances : 0, LoadMs, *SetText, *CvarText);
	if (Look)
	{
		Json += FString::Printf(TEXT(" \"gi_method\": %d, \"reflection_method\": %d,\n"),
			(int32)Look->Settings.DynamicGlobalIlluminationMethod, (int32)Look->Settings.ReflectionMethod);
	}
	// What each reported console variable was while frames were measured
	// (null: this build has no such variable).
	Json += TEXT(" \"cvars\": {");
	for (int32 I = 0; I < UE_ARRAY_COUNT(Reported); ++I)
	{
		IConsoleVariable* Variable = IConsoleManager::Get().FindConsoleVariable(Reported[I]);
		Json += FString::Printf(TEXT("%s\"%s\": %s"), I > 0 ? TEXT(", ") : TEXT(""), Reported[I],
			Variable ? *FString::Printf(TEXT("\"%s\""), *Variable->GetString()) : TEXT("null"));
	}
	Json += TEXT("},\n \"missing\": [");
	for (int32 I = 0; I < Missing.Num(); ++I)
	{
		Json += FString::Printf(TEXT("%s\"%s\""), I > 0 ? TEXT(", ") : TEXT(""), *Missing[I]);
	}
	Json += TEXT("],\n");
	Json += FString::Printf(TEXT(" \"frames\": %d, \"seconds\": %.3f, \"measure_start_unix\": %.3f,\n"), N, Total / 1000.0, StartedUnix);
	Json += FString::Printf(TEXT(" \"fps_average\": %.2f, \"mean_ms\": %.3f, \"median_ms\": %.3f, \"p95_ms\": %.3f, \"p99_ms\": %.3f, \"worst_ms\": %.3f,\n"),
		1000.0 * N / Total, Total / N, Sorted[N / 2], Sorted[(int32)(N * 0.95)], Sorted[(int32)(N * 0.99)], Sorted[N - 1]);
	Json += FString::Printf(TEXT(" \"low_1_percent_fps\": %.2f, \"low_01_percent_fps\": %.2f,\n"), Low(0.01), Low(0.001));
	if (Timed > 0)
	{
		Json += FString::Printf(TEXT(" \"cpu_main_thread_ms\": %.3f, \"cpu_render_thread_ms\": %.3f, \"cpu_rhi_thread_ms\": %.3f, \"gpu_ms\": %.3f,\n"),
			GameThreadMs / Timed, RenderThreadMs / Timed, RhiThreadMs / Timed, GpuMs / Timed);
	}
	Json += TEXT(" \"frame_ms\": [");
	for (int32 I = 0; I < N; ++I)
	{
		if (I > 0) Json += TEXT(",");
		Json += FString::Printf(TEXT("%.3f"), Times[I]);
	}
	Json += TEXT("]\n}\n");
	FFileHelper::SaveStringToFile(Json, *OutPath);
	UE_LOG(LogTemp, Display, TEXT("HOMESTEAD_RESULT written to %s"), *OutPath);
	FPlatformMisc::RequestExit(false, TEXT("HomesteadBench"));
}

AHomesteadGameMode::AHomesteadGameMode()
{
	DefaultPawnClass = nullptr;
	HUDClass = AHomesteadHUD::StaticClass();
}

void AHomesteadHUD::DrawHUD()
{
	Super::DrawHUD();
	if (!Running || !Running->bTour || Running->TourTime < 0.f || !Canvas) return;
	const float Time = Running->TourTime;
	const float Width = Canvas->SizeX, Height = Canvas->SizeY;
	const float Bars = Letterbox * FMath::Clamp(Time / LetterboxRamp, 0.f, 1.f) * Height;
	DrawRect(FLinearColor::Black, 0.f, 0.f, Width, Bars);
	DrawRect(FLinearColor::Black, 0.f, Height - Bars, Width, Bars);
	float Fade = 0.f;
	for (const auto& F : Fades)
	{
		if (Time >= F[0] && Time <= F[1])
		{
			Fade = FMath::Lerp(F[2], F[3], (Time - F[0]) / (F[1] - F[0]));
		}
	}
	if (Fade > 0.f)
	{
		DrawRect(FLinearColor(0.f, 0.f, 0.f, Fade), 0.f, 0.f, Width, Height);
	}
}
