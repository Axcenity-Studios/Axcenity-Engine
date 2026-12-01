#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "GameFramework/GameModeBase.h"
#include "GameFramework/HUD.h"
#include "HomesteadBench.generated.h"

class AHomesteadWorld;
class ACameraActor;
class APostProcessVolume;
class ADirectionalLight;
class ASkyLight;
class AExponentialHeightFog;
class AVolumetricCloud;

/// The tour's camera at one sixtieth of a second, in the engine's space
/// (studs; ahead is -Z, a positive pitch looks up, a positive yaw turns
/// toward -X).
USTRUCT()
struct FHomesteadPose
{
	GENERATED_BODY()

	UPROPERTY()
	FVector3f Position = FVector3f::ZeroVector;

	UPROPERTY()
	float Pitch = 0.f;

	UPROPERTY()
	float Yaw = 0.f;

	/// Vertical, in degrees.
	UPROPERTY()
	float Fov = 36.f;
};

/// Runs one benchmark and quits, as the Unity port's HomesteadBench does: a
/// still view, or the tour's camera at a sixtieth of a second of game time
/// a frame. Frame time is the wall time between the starts of consecutive
/// frames.
///
///   -hs-view x,y,z,pitch,yaw,fov   a still view (the engine's numbers)
///   -hs-tour <seconds>             the tour from its start, this long
///   -hs-frames <n>                 frames measured for a still (600)
///   -hs-warmup <n>                 frames before measuring (240)
///   -hs-out <file.json>            where the result goes
///   -hs-shot <file.png>            a picture of the last warm-up frame
///   -hs-set name=value,...         changes the look for this run (Set)
///
/// The window's size is Unreal's own -ResX, -ResY and -windowed.
UCLASS()
class HOMESTEADUE_API AHomesteadBench : public AActor
{
	GENERATED_BODY()

public:
	AHomesteadBench();

	UPROPERTY()
	TObjectPtr<AHomesteadWorld> World;

	UPROPERTY()
	TObjectPtr<ACameraActor> View;

	UPROPERTY()
	TObjectPtr<APostProcessVolume> Look;

	UPROPERTY()
	TObjectPtr<ADirectionalLight> Sun;

	UPROPERTY()
	TObjectPtr<ASkyLight> SkyLight;

	UPROPERTY()
	TObjectPtr<AExponentialHeightFog> Fog;

	UPROPERTY()
	TObjectPtr<AVolumetricCloud> Clouds;

	UPROPERTY()
	TArray<FHomesteadPose> Track;

	/// Centimetres a stud.
	UPROPERTY()
	float Stud = 35.f;

	/// The direction to the sun, in the engine's space (the dump's): set on
	/// the light as play starts, as a light's turn saved in the level was
	/// found to come back as straight down.
	UPROPERTY()
	FVector3f SunToward = FVector3f(0.f, 1.f, 0.f);

	/// The tour's time while it plays, for the HUD's bars and fades; -1 otherwise.
	float TourTime = -1.f;
	bool bTour = false;

	virtual void BeginPlay() override;
	virtual void EndPlay(const EEndPlayReason::Type Reason) override;
	virtual void Tick(float DeltaSeconds) override;

private:
	void Place(const FHomesteadPose& Pose);
	void Focus(float Seconds);
	void Set(const FString& Settings);
	void Finish();
	void BeginFrame();

	FString OutPath;
	FString ShotPath;
	FString SetText;
	FString CvarText;
	int32 Frames = 600;
	int32 Warmup = 240;
	int32 Frame = 0;
	FHomesteadPose Still;
	double LoadMs = 0.0;
	double StartedUnix = 0.0;
	bool bMeasuring = false;
	bool bDone = false;
	TArray<double> Starts;
	double GameThreadMs = 0.0, RenderThreadMs = 0.0, RhiThreadMs = 0.0, GpuMs = 0.0;
	int32 Timed = 0;
	FDelegateHandle BeginFrameHandle;
};

/// No pawn: the benchmark's camera is the view.
UCLASS()
class HOMESTEADUE_API AHomesteadGameMode : public AGameModeBase
{
	GENERATED_BODY()

public:
	AHomesteadGameMode();
};

/// The tour's letterbox bars and fades to black.
UCLASS()
class HOMESTEADUE_API AHomesteadHUD : public AHUD
{
	GENERATED_BODY()

public:
	virtual void DrawHUD() override;
};
