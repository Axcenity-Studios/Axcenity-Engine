#include "Containers/Ticker.h"
#include "HomesteadImport.h"
#include "Misc/CommandLine.h"
#include "Misc/CoreDelegates.h"
#include "Misc/Parse.h"
#include "Modules/ModuleManager.h"

/// With `-HomesteadImport=<dump folder>` on the editor's command line,
/// imports the dump once the editor is up, saves and quits
/// (HomesteadImport.h).
class FHomesteadUEEditorModule : public IModuleInterface
{
public:
	virtual void StartupModule() override
	{
		if (!FParse::Value(FCommandLine::Get(), TEXT("-HomesteadImport="), Dump, false))
		{
			return;
		}
		FCoreDelegates::GetOnPostEngineInit().AddLambda([this]()
		{
			// A few frames in, so the editor's world and subsystems are up.
			FTSTicker::GetCoreTicker().AddTicker(FTickerDelegate::CreateLambda([this](float)
			{
				if (++Frames < 30) return true;
				const bool bDone = HomesteadImport::Run(Dump);
				UE_LOG(LogTemp, Display, TEXT("HOMESTEAD_IMPORT %s"), bDone ? TEXT("succeeded") : TEXT("failed"));
				FPlatformMisc::RequestExitWithStatus(false, bDone ? 0 : 1);
				return false;
			}));
		});
	}

private:
	FString Dump;
	int32 Frames = 0;
};

IMPLEMENT_MODULE(FHomesteadUEEditorModule, HomesteadUEEditor);
