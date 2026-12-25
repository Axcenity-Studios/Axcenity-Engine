//! UIKit's scene life cycle, which apps built with the iOS 27 SDK must use:
//! without it UIKit stops the app at launch ("UIScene life cycle is
//! required for apps built with this SDK"). The app opts in with the
//! `UIApplicationSceneManifest` in its `Info.plist`
//! (`scripts/ios/build-app.sh`). UIKit then connects a window scene soon
//! after launching, and shows only windows placed in a scene.
//!
//! winit 0.30 makes its window on the screen, not in a scene, so the
//! player places it in the app's scene once one is connected ([`place`],
//! tried every turn of the event loop until it's done). winit 0.31 does
//! this itself (rust-windowing/winit#4888); this module goes when the
//! engine moves to it.
//!
//! UIKit is reached through Objective-C, so this module uses `unsafe` for
//! the window's view from its handle and for one UIKit constant.
#![allow(unsafe_code)]

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_ui_kit::{
    UIApplication, UICoordinateSpace, UIView, UIWindowScene, UIWindowSceneSessionRoleApplication,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

/// Places `window` in the app's window scene. True once it's in a scene
/// (placed now or before, or by UIKit itself for an app without the
/// manifest); false while no scene is connected yet, to try again later.
pub(crate) fn place(window: &Window) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::UiKit(handle) = handle.as_raw() else {
        return true;
    };
    // SAFETY: winit's UIKit handle is its window's view, which lives as
    // long as the window, and this runs on the main thread.
    let view: &UIView = unsafe { handle.ui_view.cast::<UIView>().as_ref() };
    let Some(ui_window) = view.window() else {
        return false;
    };
    if ui_window.windowScene().is_some() {
        return true;
    }
    let Some(scene) = application_scene(mtm) else {
        return false;
    };
    ui_window.setWindowScene(Some(&scene));
    // winit sized the window to the screen as it stood before the scene
    // (perhaps upright, for a game that plays on its side); the scene's
    // own bounds are what it shows. The view's layout then sends winit's
    // `Resized`.
    // (`effectiveGeometry.coordinateSpace` replaces it from iOS 16, but
    // this one works on every version.)
    #[allow(deprecated)]
    ui_window.setFrame(scene.coordinateSpace().bounds());
    // winit showed the window as it made it, which does nothing outside a
    // scene.
    ui_window.makeKeyAndVisible();
    log::info!("the window is in the app's scene");
    true
}

/// The connected scene that shows the app's windows. The system may
/// connect scenes of its own (an iPhone app on a Mac gets one for its
/// system interface), whose windows never appear.
fn application_scene(mtm: MainThreadMarker) -> Option<Retained<UIWindowScene>> {
    // SAFETY: a constant string UIKit defines.
    let application = unsafe { UIWindowSceneSessionRoleApplication };
    UIApplication::sharedApplication(mtm)
        .connectedScenes()
        .iter()
        .filter_map(|scene| scene.downcast::<UIWindowScene>().ok())
        .find(|scene| *scene.session().role() == *application)
}
