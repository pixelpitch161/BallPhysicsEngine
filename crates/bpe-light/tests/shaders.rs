//! The card programs compile on this machine's graphics device.

#[test]
fn programs_compile() {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
    let _ = bpe_light::LightEngine::new(device, queue);
}
