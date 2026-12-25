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
//! It also reads the safe area ([`safe_area`]) from the view itself:
//! winit 0.30 works it out from the window's frame converted to the
//! screen's space, which on an iPhone held sideways gave the upright
//! phone's insets (top and bottom) for the whole run.
//!
//! UIKit is reached through Objective-C, so this module uses `unsafe` for
//! the window's view from its handle and for one UIKit constant.
#![allow(unsafe_code)]

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_ui_kit::{
    UIApplication, UICoordinateSpace, UIView, UIWindow, UIWindowScene,
    UIWindowSceneSessionRoleApplication,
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
    let Some(view) = view_of(window) else {
        return true;
    };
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
    // Its view controller was set up for the window outside any scene;
    // setting it again has UIKit lay it out for the scene's orientation,
    // as winit does for windows made before launch.
    let controller = ui_window.rootViewController();
    ui_window.setRootViewController(None);
    ui_window.setRootViewController(controller.as_deref());
    // winit showed the window as it made it, which does nothing outside a
    // scene.
    ui_window.makeKeyAndVisible();
    #[allow(deprecated)]
    let orientation = scene.interfaceOrientation().0;
    log::info!("the window is in the app's scene (orientation {orientation})");
    true
}

/// What the notch or Dynamic Island, the rounded corners and the home bar
/// cover of `window`, in physical pixels: left, top, right, bottom. This
/// is the view's own safe area, which UIKit keeps up to date as the phone
/// turns. `None` while the view isn't in a window.
pub(crate) fn safe_area(window: &Window) -> Option<[f32; 4]> {
    let view = view_of(window)?;
    let ui_window: Retained<UIWindow> = view.window()?;
    let insets = view.safeAreaInsets();
    let scale = window.scale_factor() as f32;
    let area = [insets.left, insets.top, insets.right, insets.bottom];
    let area = area.map(|inset| (inset as f32 * scale).max(0.0));
    let window_insets = ui_window.safeAreaInsets();
    log::trace!(
        "safe area of the view {area:?}, of its window {:?} (points)",
        [
            window_insets.left,
            window_insets.top,
            window_insets.right,
            window_insets.bottom
        ]
    );
    Some(area)
}

/// winit's view of `window`, which fills it. `None` for a window that
/// isn't UIKit's.
fn view_of(window: &Window) -> Option<&UIView> {
    MainThreadMarker::new()?;
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::UiKit(handle) = handle.as_raw() else {
        return None;
    };
    // SAFETY: winit's UIKit handle is its window's view, which lives as
    // long as the window (and so as long as the borrow of it here), and
    // this runs on the main thread.
    Some(unsafe { handle.ui_view.cast::<UIView>().as_ref() })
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
