#[macro_export]
macro_rules! described {
    ($name:ident { $($field:ident: $value:expr),+ $(,)? }) => {
        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $value),+ }
            }
        }

        const _: () = {
            use $crate::reflect as r;

            impl r::Reflect for $name {
                fn kind() -> String {
                    let fields = [$(format!(
                        "{}: {}",
                        stringify!($field),
                        r::kind_of(|value: &Self| &value.$field)
                    )),+];
                    format!("{{{}}}", fields.join(", "))
                }

                fn show(&self) -> r::Value {
                    let mut fields = r::object();
                    $(fields.insert(stringify!($field).into(), r::Reflect::show(&self.$field));)+
                    r::Value::Object(fields)
                }

                fn pick(&self, path: &[&str]) -> Option<r::Value> {
                    let Some((first, rest)) = path.split_first() else {
                        return Some(r::Reflect::show(self));
                    };
                    $(if *first == stringify!($field) {
                        return r::Reflect::pick(&self.$field, rest);
                    })+
                    None
                }

                fn parse(value: &r::Value) -> r::Result<Self> {
                    let mut next = Self::default();
                    r::Reflect::patch(&mut next, value)?;
                    Ok(next)
                }

                fn encode(&self, out: &mut Vec<u8>) {
                    $(r::Reflect::encode(&self.$field, out);)+
                }

                fn decode(input: &mut &[u8]) -> r::Result<Self> {
                    Ok(Self { $($field: r::Reflect::decode(input)?),+ })
                }

                fn shape() -> u64 {
                    r::shape_with::<Self>(&[$(
                        r::name_hash(stringify!($field)),
                        ::std::mem::offset_of!(Self, $field) as u64,
                        r::shape_of(|value: &Self| &value.$field)
                    ),+])
                }

                fn adapt(old: Option<&r::Value>) -> r::Result<Self> {
                    let mut next = Self::default();
                    $(if let Some(value) = old.and_then(|old| old.get(stringify!($field)))
                        && let Ok(value) = r::Reflect::adapt(Some(value))
                    {
                        next.$field = value;
                    })+
                    Ok(next)
                }

                fn patch(&mut self, value: &r::Value) -> r::Result<()> {
                    let known = [$(stringify!($field)),+];
                    r::patch_fields(value, &known, |_, _| Ok(()))?;
                    let mut bytes = Vec::new();
                    r::Reflect::encode(self, &mut bytes);
                    let mut next: Self = r::Reflect::decode(&mut bytes.as_slice())?;
                    r::patch_fields(value, &known, |name, value| {
                        $(if name == stringify!($field) {
                            return r::Reflect::patch(&mut next.$field, value);
                        })+
                        Ok(())
                    })?;
                    *self = next;
                    Ok(())
                }
            }
        };
    };
    ($name:ident) => {
        impl Default for $name {
            fn default() -> Self {
                Self
            }
        }
        const _: () = {
            use $crate::reflect::reflect;
            reflect!(struct $name);
        };
    };
}

#[macro_export]
macro_rules! part {
    ($name:ident $($rest:tt)*) => {
        $crate::described!($name $($rest)*);
        impl $crate::ecs::Component for $name {}
    };
}

#[macro_export]
macro_rules! resource {
    ($name:ident $($rest:tt)*) => {
        $crate::described!($name $($rest)*);
        impl $crate::ecs::Resource for $name {}
    };
}
