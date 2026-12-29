//! The module state is JSON. This keeps the names and types in one place.
use rgine_module_api::{Value, json};

pub trait Field: Sized {
    fn read(value: &Value) -> Self;
    fn write(&self) -> Value;
}

impl Field for f64 {
    fn read(value: &Value) -> Self {
        value.as_f64().unwrap_or(0.)
    }
    fn write(&self) -> Value {
        json!(self)
    }
}

impl Field for i64 {
    fn read(value: &Value) -> Self {
        value.as_i64().unwrap_or(0)
    }
    fn write(&self) -> Value {
        json!(self)
    }
}

impl Field for bool {
    fn read(value: &Value) -> Self {
        value.as_bool().unwrap_or(false)
    }
    fn write(&self) -> Value {
        json!(self)
    }
}

impl Field for String {
    fn read(value: &Value) -> Self {
        value.as_str().unwrap_or("").to_owned()
    }
    fn write(&self) -> Value {
        json!(self)
    }
}

impl Field for Value {
    fn read(value: &Value) -> Self {
        value.clone()
    }
    fn write(&self) -> Value {
        self.clone()
    }
}

impl Field for [f64; 3] {
    fn read(value: &Value) -> Self {
        [0, 1, 2].map(|axis| f64::read(&value[axis]))
    }
    fn write(&self) -> Value {
        json!(self)
    }
}

impl<T: Field> Field for Vec<T> {
    fn read(value: &Value) -> Self {
        let items = value.as_array().map(Vec::as_slice).unwrap_or(&[]);
        items.iter().map(T::read).collect()
    }
    fn write(&self) -> Value {
        Value::Array(self.iter().map(T::write).collect())
    }
}

macro_rules! record {
    ($(#[$doc:meta])* $title:ident { $($(#[$note:meta])* $name:ident: $kind:ty,)+ }) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Default)]
        pub struct $title {
            $($(#[$note])* pub $name: $kind,)+
        }
        impl $crate::state::Field for $title {
            fn read(value: &rgine_module_api::Value) -> Self {
                Self { $($name: $crate::state::Field::read(&value[stringify!($name)]),)+ }
            }
            fn write(&self) -> rgine_module_api::Value {
                let fields = [$((
                    stringify!($name).to_owned(),
                    $crate::state::Field::write(&self.$name),
                ),)+];
                rgine_module_api::Value::Object(fields.into_iter().collect())
            }
        }
    };
}
pub(crate) use record;
