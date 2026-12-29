//! How the player holds the device, from the accelerometer. It runs only while
//! something needs the answer.
use ndk_sys::{
    ALooper_pollOnce, ALooper_prepare, ASENSOR_TYPE_ACCELEROMETER, ASensorEvent,
    ASensorEventQueue_disableSensor, ASensorEventQueue_enableSensor, ASensorEventQueue_getEvents,
    ASensorEventQueue_setEventRate, ASensorManager_createEventQueue,
    ASensorManager_destroyEventQueue, ASensorManager_getDefaultSensor, ASensorManager_getInstance,
};
use std::{
    ptr::null_mut,
    sync::{Arc, Mutex, PoisonError, Weak},
    thread,
};

const INTERVAL_MICROSECONDS: i32 = 100_000;
/// Metres per second squared across the screen. A device that lies flat has less.
const LYING: f32 = 4.;

type Up = Mutex<Option<[f32; 2]>>;

/// Reads the sensor on its own thread, because the looper of the main thread
/// belongs to the event loop.
#[derive(Default)]
pub(crate) struct Tilt(Option<Arc<Up>>);

impl Tilt {
    /// The direction that is up for the player in the axes of the device, or
    /// nothing before the first answer and while it lies flat.
    pub fn up(&mut self) -> Option<[f32; 2]> {
        let shared = self.0.get_or_insert_with(|| {
            let shared = Arc::default();
            let reader = Arc::downgrade(&shared);
            // Without the thread there is no answer, as without a sensor.
            let _ = thread::Builder::new()
                .name("rgine-tilt".into())
                .spawn(move || read(&reader));
            shared
        });
        *shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The thread ends after its next look at the sensor.
    pub fn stop(&mut self) {
        self.0 = None;
    }
}

fn read(shared: &Weak<Up>) {
    // SAFETY: the looper, queue and sensor stay on this thread. The queue is
    // destroyed once, after its last use, and the system owns the others.
    unsafe {
        #[allow(deprecated, reason = "the replacement needs the package name")]
        let manager = ASensorManager_getInstance();
        if manager.is_null() {
            return;
        }
        let sensor = ASensorManager_getDefaultSensor(manager, ASENSOR_TYPE_ACCELEROMETER as _);
        let looper = ALooper_prepare(0);
        if sensor.is_null() || looper.is_null() {
            return;
        }
        let queue = ASensorManager_createEventQueue(manager, looper, 1, None, null_mut());
        if queue.is_null() {
            return;
        }
        if ASensorEventQueue_enableSensor(queue, sensor) == 0 {
            ASensorEventQueue_setEventRate(queue, sensor, INTERVAL_MICROSECONDS);
            while shared.strong_count() > 0 {
                ALooper_pollOnce(200, null_mut(), null_mut(), null_mut());
                let mut event = std::mem::zeroed::<ASensorEvent>();
                while ASensorEventQueue_getEvents(queue, &mut event, 1) > 0 {
                    let [x, y, ..] = event.__bindgen_anon_1.__bindgen_anon_1.data;
                    if let Some(shared) = shared.upgrade() {
                        *shared.lock().unwrap_or_else(PoisonError::into_inner) =
                            (x.hypot(y) > LYING).then_some([x, y]);
                    }
                }
            }
            ASensorEventQueue_disableSensor(queue, sensor);
        }
        ASensorManager_destroyEventQueue(manager, queue);
    }
}
