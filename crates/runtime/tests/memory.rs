//! Rejected Rust module state must release its temporary allocations.
use rgine_module_api::StateV1;
use serde_json::{Value, json};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

thread_local!(static LIVE: Cell<i64> = const { Cell::new(0) });

struct Counter;

fn add(bytes: i64) {
    LIVE.with(|live| live.set(live.get() + bytes));
}

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        add(layout.size() as i64);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        add(-(layout.size() as i64));
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        add(size as i64 - layout.size() as i64);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static COUNTER: Counter = Counter;

#[test]
fn invalid_state_rejection_leaks_nothing() {
    for (value, message) in [
        (json!({"data":vec![0; 100_000]}), "limit"),
        (
            json!({"data":(1..40).fold(Value::Null, |value, _| json!([value]))}),
            "nests",
        ),
        (json!({"count":(1_u64 << 53) + 1}), "53 bits"),
    ] {
        let fail = |times| {
            for _ in 0..times {
                let mut state = StateV1::new(value.clone());
                let error = state.normalize().unwrap_err().to_string();
                assert!(error.contains(message), "{error}");
            }
        };
        fail(5);
        let before = LIVE.get();
        fail(50);
        assert!(
            LIVE.get() - before < 4096,
            "{message}: {}",
            LIVE.get() - before
        );
    }
}
