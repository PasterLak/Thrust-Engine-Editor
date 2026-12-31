thrust_platform::android_entry!(play);

fn play() -> thrust_core::Result<()> {
    thrust_stage::play_packed()
}
