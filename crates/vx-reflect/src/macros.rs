//! `record!` and `enum_str!`.

/// Declare a struct whose fields have defaults, doc comments and optional units, and implement
/// `Default`, [`Reflect`](crate::Reflect), `Debug`, `Clone` and `PartialEq` for it.
///
/// ```
/// use vx_reflect::{record, Reflect, json};
///
/// record! {
///     /// Camera settings.
///     #[derive(Copy)]
///     pub struct Camera {
///         /// Vertical field of view.
///         #[unit = "deg"]
///         pub fov: f32 = 60.0,
///         /// Near plane distance.
///         #[unit = "m"]
///         pub near: f32 = 0.05,
///         pub exposure: f32,          // no default given: Default::default() (0.0)
///         pub enabled: bool = true,
///     }
/// }
///
/// let cam = Camera::from_json(&json!({"fov": 75.0})).unwrap();
/// assert_eq!((cam.fov, cam.near, cam.enabled), (75.0, 0.05, true));
/// assert!(Camera::from_json(&json!({"fovv": 75.0})).is_err()); // unknown field
/// assert_eq!(cam.get_path("near").unwrap(), json!(0.05));
/// ```
///
/// Syntax, in this order:
///
/// * Struct attributes, in any order: doc comments (they become the schema `"description"`),
///   `#[open]` (unknown JSON fields are ignored instead of rejected), and any other attribute,
///   which is passed through to the struct (for example `#[derive(Copy, Eq)]`).
/// * `pub struct Name { ... }` (any visibility; no generics, no lifetimes, no tuple structs).
/// * Each field: attributes in any order — doc comments (`"description"`), at most one
///   `#[unit = "..."]` (`"x-unit"`), any other attribute (passed through) — then
///   `vis name: Type`, then optionally `= default_expr`. A field without a default uses
///   `Default::default()`. Fields are separated by commas; a trailing comma is allowed.
///
/// Semantics:
///
/// * JSON field names are the Rust field names (a raw identifier `r#type` is `"type"`).
/// * `from_json` requires an object. Missing fields take their declared default. Present
///   fields are parsed by their own type, so a partially given nested record takes *its own*
///   field defaults for its missing fields (the same meaning as JSON Schema `"default"`).
/// * Unknown fields are an error naming the field, unless the record is `#[open]`; an open
///   record ignores (drops) them.
/// * The schema is registered under the struct name in the [`SchemaRegistry`](crate::SchemaRegistry):
///   `{"type": "object", "title", "description", "properties": {...},
///   "additionalProperties": false}` (`additionalProperties` is omitted for open records). Each
///   property carries the field type's schema plus `"description"`, `"x-unit"` and `"default"`.
/// * `get_path`/`set_path` segments name fields; `set_path` leaves the value unchanged on error.
/// * Generated items: the struct, `Name::FIELD_NAMES`, `Name::OPEN`, and the trait impls.
#[macro_export]
macro_rules! record {
    ($($body:tt)*) => {
        $crate::__record_attrs! { [] [] [] $($body)* }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __record_attrs {
    // Doc comment.
    ([$($doc:expr),*] [$($open:ident)?] [$(#[$attr:meta])*] #[doc = $d:expr] $($rest:tt)*) => {
        $crate::__record_attrs! { [$($doc,)* $d] [$($open)?] [$(#[$attr])*] $($rest)* }
    };
    // `#[open]` marker.
    ([$($doc:expr),*] [] [$(#[$attr:meta])*] #[open] $($rest:tt)*) => {
        $crate::__record_attrs! { [$($doc),*] [open] [$(#[$attr])*] $($rest)* }
    };
    // Any other attribute is passed through to the struct.
    ([$($doc:expr),*] [$($open:ident)?] [$(#[$attr:meta])*] #[$m:meta] $($rest:tt)*) => {
        $crate::__record_attrs! { [$($doc),*] [$($open)?] [$(#[$attr])* #[$m]] $($rest)* }
    };
    // The struct itself: start munching fields.
    ([$($doc:expr),*] [$($open:ident)?] [$(#[$attr:meta])*] $vis:vis struct $name:ident { $($body:tt)* }) => {
        $crate::__record_fields! {
            @head [[$($doc),*] [$($open)?] [$(#[$attr])*] [$vis] $name]
            @done []
            @cur [] [] []
            @rest $($body)*
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __record_fields {
    // All fields read.
    (@head $head:tt @done [$($done:tt)*] @cur [] [] [] @rest) => {
        $crate::__record_impl! { $head [$($done)*] }
    };
    // Field doc comment.
    (@head $head:tt @done [$($done:tt)*] @cur [$($fd:expr),*] [$($fu:expr)?] [$(#[$fa:meta])*]
     @rest #[doc = $d:expr] $($rest:tt)*) => {
        $crate::__record_fields! {
            @head $head @done [$($done)*] @cur [$($fd,)* $d] [$($fu)?] [$(#[$fa])*] @rest $($rest)*
        }
    };
    // Field unit.
    (@head $head:tt @done [$($done:tt)*] @cur [$($fd:expr),*] [] [$(#[$fa:meta])*]
     @rest #[unit = $u:expr] $($rest:tt)*) => {
        $crate::__record_fields! {
            @head $head @done [$($done)*] @cur [$($fd),*] [$u] [$(#[$fa])*] @rest $($rest)*
        }
    };
    // Any other field attribute is passed through.
    (@head $head:tt @done [$($done:tt)*] @cur [$($fd:expr),*] [$($fu:expr)?] [$(#[$fa:meta])*]
     @rest #[$m:meta] $($rest:tt)*) => {
        $crate::__record_fields! {
            @head $head @done [$($done)*] @cur [$($fd),*] [$($fu)?] [$(#[$fa])* #[$m]] @rest $($rest)*
        }
    };
    // Field with a default, followed by more.
    (@head $head:tt @done [$($done:tt)*] @cur [$($fd:expr),*] [$($fu:expr)?] [$(#[$fa:meta])*]
     @rest $fvis:vis $fname:ident : $fty:ty = $fdef:expr , $($rest:tt)*) => {
        $crate::__record_fields! {
            @head $head
            @done [$($done)* { [$($fd),*] [$($fu)?] [$(#[$fa])*] [$fvis] $fname [$fty] [$fdef] }]
            @cur [] [] []
            @rest $($rest)*
        }
    };
    // Last field with a default.
    (@head $head:tt @done [$($done:tt)*] @cur [$($fd:expr),*] [$($fu:expr)?] [$(#[$fa:meta])*]
     @rest $fvis:vis $fname:ident : $fty:ty = $fdef:expr) => {
        $crate::__record_fields! {
            @head $head
            @done [$($done)* { [$($fd),*] [$($fu)?] [$(#[$fa])*] [$fvis] $fname [$fty] [$fdef] }]
            @cur [] [] []
            @rest
        }
    };
    // Field without a default, followed by more.
    (@head $head:tt @done [$($done:tt)*] @cur [$($fd:expr),*] [$($fu:expr)?] [$(#[$fa:meta])*]
     @rest $fvis:vis $fname:ident : $fty:ty , $($rest:tt)*) => {
        $crate::__record_fields! {
            @head $head
            @done [$($done)* { [$($fd),*] [$($fu)?] [$(#[$fa])*] [$fvis] $fname [$fty] [] }]
            @cur [] [] []
            @rest $($rest)*
        }
    };
    // Last field without a default.
    (@head $head:tt @done [$($done:tt)*] @cur [$($fd:expr),*] [$($fu:expr)?] [$(#[$fa:meta])*]
     @rest $fvis:vis $fname:ident : $fty:ty) => {
        $crate::__record_fields! {
            @head $head
            @done [$($done)* { [$($fd),*] [$($fu)?] [$(#[$fa])*] [$fvis] $fname [$fty] [] }]
            @cur [] [] []
            @rest
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __record_default {
    () => {
        ::core::default::Default::default()
    };
    ($e:expr) => {
        $e
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __record_open {
    () => {
        false
    };
    (open) => {
        true
    };
}

// Bindings in generated code (here and in `enum_str!`) are prefixed with `__vx_`: hygiene keeps
// them apart from the caller's local variables, but not from constants, statics or unit structs
// with the same name, which would turn a plain `value` binding into a pattern
// (`tests/hygiene.rs`).
#[doc(hidden)]
#[macro_export]
macro_rules! __record_impl {
    (
        [[$($doc:expr),*] [$($open:ident)?] [$(#[$attr:meta])*] [$vis:vis] $name:ident]
        [$({ [$($fd:expr),*] [$($fu:expr)?] [$(#[$fa:meta])*] [$fvis:vis] $fname:ident [$fty:ty] [$($fdef:expr)?] })*]
    ) => {
        $(#[doc = $doc])*
        $(#[$attr])*
        #[derive(Debug, Clone, PartialEq)]
        $vis struct $name {
            $(
                $(#[doc = $fd])*
                $(#[$fa])*
                $fvis $fname: $fty,
            )*
        }

        impl $name {
            /// JSON field names, in declaration order.
            pub const FIELD_NAMES: &'static [&'static str] =
                &[$($crate::__private::field_name(::core::stringify!($fname))),*];
            /// `true` if unknown JSON fields are ignored instead of rejected (`#[open]`).
            pub const OPEN: bool = $crate::__record_open!($($open)?);
        }

        impl ::core::default::Default for $name {
            fn default() -> Self {
                Self { $($fname: $crate::__record_default!($($fdef)?),)* }
            }
        }

        // Records without fields leave some generated bindings unused.
        #[allow(unused_mut, unused_variables)]
        impl $crate::Reflect for $name {
            fn to_json(&self) -> $crate::Value {
                let mut __vx_map = $crate::Map::with_capacity(Self::FIELD_NAMES.len());
                $(
                    __vx_map.insert(
                        $crate::__private::field_name(::core::stringify!($fname)),
                        $crate::Reflect::to_json(&self.$fname),
                    );
                )*
                $crate::Value::Object(__vx_map)
            }

            fn from_json(__vx_value: &$crate::Value) -> ::core::result::Result<Self, $crate::ReflectError> {
                let __vx_map = $crate::__private::expect_object(__vx_value)?;
                if !Self::OPEN {
                    $crate::__private::check_unknown_fields(__vx_map, Self::FIELD_NAMES)?;
                }
                ::core::result::Result::Ok(Self {
                    $(
                        $fname: match __vx_map.get($crate::__private::field_name(::core::stringify!($fname))) {
                            ::core::option::Option::Some(__vx_v) => <$fty as $crate::Reflect>::from_json(__vx_v).map_err(|__vx_e| {
                                __vx_e.in_segment($crate::__private::field_name(::core::stringify!($fname)))
                            })?,
                            ::core::option::Option::None => $crate::__record_default!($($fdef)?),
                        },
                    )*
                })
            }

            fn json_schema(__vx_registry: &mut $crate::SchemaRegistry) -> $crate::Value {
                __vx_registry.define::<Self>(::core::stringify!($name), |__vx_registry| {
                    let __vx_defaults = <Self as ::core::default::Default>::default();
                    let mut __vx_properties = $crate::Map::with_capacity(Self::FIELD_NAMES.len());
                    $(
                        __vx_properties.insert(
                            $crate::__private::field_name(::core::stringify!($fname)),
                            $crate::__private::field_schema(
                                <$fty as $crate::Reflect>::json_schema(__vx_registry),
                                &[$($fd),*],
                                { let __vx_unit: &[&str] = &[$($fu),*]; __vx_unit.first().copied() },
                                $crate::Reflect::to_json(&__vx_defaults.$fname),
                            ),
                        );
                    )*
                    $crate::__private::record_schema(::core::stringify!($name), &[$($doc),*], __vx_properties, Self::OPEN)
                })
            }

            fn get_path_segments(
                &self,
                __vx_path: &[&str],
            ) -> ::core::result::Result<$crate::Value, $crate::ReflectError> {
                let ::core::option::Option::Some((__vx_first, __vx_rest)) = __vx_path.split_first() else {
                    return ::core::result::Result::Ok($crate::Reflect::to_json(self));
                };
                $(
                    if *__vx_first == $crate::__private::field_name(::core::stringify!($fname)) {
                        return $crate::Reflect::get_path_segments(&self.$fname, __vx_rest)
                            .map_err(|__vx_e| __vx_e.in_segment(__vx_first));
                    }
                )*
                ::core::result::Result::Err($crate::__private::unknown_field(__vx_first, Self::FIELD_NAMES))
            }

            fn set_path_segments(
                &mut self,
                __vx_path: &[&str],
                __vx_value: &$crate::Value,
            ) -> ::core::result::Result<(), $crate::ReflectError> {
                let ::core::option::Option::Some((__vx_first, __vx_rest)) = __vx_path.split_first() else {
                    *self = <Self as $crate::Reflect>::from_json(__vx_value)?;
                    return ::core::result::Result::Ok(());
                };
                $(
                    if *__vx_first == $crate::__private::field_name(::core::stringify!($fname)) {
                        return $crate::Reflect::set_path_segments(&mut self.$fname, __vx_rest, __vx_value)
                            .map_err(|__vx_e| __vx_e.in_segment(__vx_first));
                    }
                )*
                ::core::result::Result::Err($crate::__private::unknown_field(__vx_first, Self::FIELD_NAMES))
            }
        }
    };
}

/// Declare a C-like enum serialised as a string, and implement [`Reflect`](crate::Reflect),
/// `Default` (the first variant), `Display`, `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`,
/// `PartialOrd` and `Ord` for it.
///
/// ```
/// use vx_reflect::{enum_str, Reflect, json};
///
/// enum_str! {
///     /// How an agent moves.
///     pub enum NavClass {
///         /// Human-sized walker (the default: first variant).
///         Human = "human",
///         /// Large creature.
///         Large = "large",
///         Flying,             // serialised as "Flying"
///     }
/// }
///
/// assert_eq!(NavClass::default(), NavClass::Human);
/// assert_eq!(NavClass::Large.to_json(), json!("large"));
/// assert_eq!(NavClass::from_json(&json!("Flying")).unwrap(), NavClass::Flying);
/// assert!(NavClass::from_json(&json!("flying")).is_err());
/// assert_eq!(NavClass::NAMES, ["human", "large", "Flying"]);
/// ```
///
/// Each variant is serialised as its name, or as the string literal after `=`. Names must be
/// unique (checked at compile time). Only doc comments are accepted as attributes (on the enum
/// and on variants). The schema is registered under the enum name:
/// `{"type": "string", "enum": [...], "title", "description"}` plus
/// `"x-enum-descriptions": {name: doc}` when any variant is documented.
#[macro_export]
macro_rules! enum_str {
    (
        $(#[doc = $doc:expr])*
        $vis:vis enum $name:ident {
            $( $(#[doc = $vdoc:expr])* $variant:ident $(= $vname:literal)? ),+ $(,)?
        }
    ) => {
        $(#[doc = $doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        $vis enum $name {
            $( $(#[doc = $vdoc])* $variant, )+
        }

        impl $name {
            /// All variants, in declaration order.
            pub const VARIANTS: &'static [Self] = &[$(Self::$variant),+];
            /// The JSON names of the variants, in declaration order.
            pub const NAMES: &'static [&'static str] = &[$($crate::__enum_name!($variant $(, $vname)?)),+];

            /// The JSON name of this variant.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $crate::__enum_name!($variant $(, $vname)?),)+
                }
            }

            /// The variant whose JSON name is the given string, if any.
            pub fn from_name(__vx_name: &str) -> ::core::option::Option<Self> {
                $(
                    if __vx_name == $crate::__enum_name!($variant $(, $vname)?) {
                        return ::core::option::Option::Some(Self::$variant);
                    }
                )+
                ::core::option::Option::None
            }
        }

        const _: () = ::core::assert!(
            $crate::__private::names_unique($name::NAMES),
            ::core::concat!("enum_str!: duplicate variant names in ", ::core::stringify!($name))
        );

        impl ::core::default::Default for $name {
            /// The first variant.
            fn default() -> Self {
                Self::VARIANTS[0]
            }
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, __vx_f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                __vx_f.write_str(self.as_str())
            }
        }

        impl $crate::Reflect for $name {
            fn to_json(&self) -> $crate::Value {
                $crate::Value::from(self.as_str())
            }

            fn from_json(__vx_value: &$crate::Value) -> ::core::result::Result<Self, $crate::ReflectError> {
                let __vx_name = $crate::__private::expect_string(__vx_value)?;
                Self::from_name(__vx_name).ok_or_else(|| $crate::__private::unknown_variant(__vx_name, Self::NAMES))
            }

            fn json_schema(__vx_registry: &mut $crate::SchemaRegistry) -> $crate::Value {
                __vx_registry.define::<Self>(::core::stringify!($name), |_| {
                    $crate::__private::enum_schema(
                        ::core::stringify!($name),
                        &[$($doc),*],
                        Self::NAMES,
                        &[$(&[$($vdoc),*]),+],
                    )
                })
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __enum_name {
    ($variant:ident) => {
        ::core::stringify!($variant)
    };
    ($variant:ident, $name:literal) => {
        $name
    };
}
