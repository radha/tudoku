//! The clock type for every target: std's own `Instant` on native, `web_time`'s on wasm,
//! because `std::time::Instant` panics on wasm32-unknown-unknown.

#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;
#[cfg(target_arch = "wasm32")]
pub use web_time::Instant;

#[cfg(test)]
mod tests {
    #[test]
    fn on_native_the_clock_is_std_s_own() {
        use std::any::TypeId;
        assert_eq!(
            TypeId::of::<super::Instant>(),
            TypeId::of::<std::time::Instant>()
        );
    }
}
