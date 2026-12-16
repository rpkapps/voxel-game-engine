//! The `json!` builder macro.

/// Build a [`Value`](crate::Value) with JSON-like syntax.
///
/// ```
/// use vx_json::{json, to_string};
/// let name = "probe";
/// let v = json!({
///     "name": name,
///     "pos": [1.0, 2.5, -3.0],
///     "count": 3,
///     "tags": [],
///     "extra": null,
///     (format!("key{}", 1)): { "nested": true },
/// });
/// assert_eq!(
///     to_string(&v).unwrap(),
///     r#"{"name":"probe","pos":[1.0,2.5,-3.0],"count":3,"tags":[],"extra":null,"key1":{"nested":true}}"#
/// );
/// ```
///
/// * `null`, `true`, `false`, `[...]` and `{...}` are JSON literals.
/// * Any other value position takes a Rust expression converted with `Value::from` (numbers,
///   strings, `bool`, `Option<T>`, `Vec<Value>`, [`Map`](crate::Map), [`Value`](crate::Value)).
/// * Keys are expressions convertible into `String`: string literals, variables, or any
///   expression in parentheses.
/// * Trailing commas are accepted. Repeated keys: the last value wins (first position kept).
///
/// Each element costs a few levels of macro recursion; very large literals may need a higher
/// `#![recursion_limit]`.
#[macro_export]
macro_rules! json {
    ($($tt:tt)+) => {
        $crate::__json_internal!($($tt)+)
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! __json_internal {
    // ---------------------------------------------------------------- arrays
    // State: `@array [finished elements] remaining tokens`.
    (@array [$($elems:expr,)*]) => {
        ::std::vec![$($elems,)*]
    };
    (@array [$($elems:expr),*]) => {
        ::std::vec![$($elems),*]
    };
    (@array [$($elems:expr,)*] null $($rest:tt)*) => {
        $crate::__json_internal!(@array [$($elems,)* $crate::__json_internal!(null)] $($rest)*)
    };
    (@array [$($elems:expr,)*] true $($rest:tt)*) => {
        $crate::__json_internal!(@array [$($elems,)* $crate::__json_internal!(true)] $($rest)*)
    };
    (@array [$($elems:expr,)*] false $($rest:tt)*) => {
        $crate::__json_internal!(@array [$($elems,)* $crate::__json_internal!(false)] $($rest)*)
    };
    (@array [$($elems:expr,)*] [$($array:tt)*] $($rest:tt)*) => {
        $crate::__json_internal!(@array [$($elems,)* $crate::__json_internal!([$($array)*])] $($rest)*)
    };
    (@array [$($elems:expr,)*] {$($map:tt)*} $($rest:tt)*) => {
        $crate::__json_internal!(@array [$($elems,)* $crate::__json_internal!({$($map)*})] $($rest)*)
    };
    (@array [$($elems:expr,)*] $next:expr, $($rest:tt)*) => {
        $crate::__json_internal!(@array [$($elems,)* $crate::__json_internal!($next),] $($rest)*)
    };
    (@array [$($elems:expr,)*] $last:expr) => {
        $crate::__json_internal!(@array [$($elems,)* $crate::__json_internal!($last)])
    };
    (@array [$($elems:expr),*] , $($rest:tt)*) => {
        $crate::__json_internal!(@array [$($elems,)*] $($rest)*)
    };
    (@array [$($elems:expr),*] $unexpected:tt $($rest:tt)*) => {
        ::std::compile_error!("json!: expected ',' between array elements")
    };

    // --------------------------------------------------------------- objects
    // State: `@object map_ident (key tokens) (remaining tokens)` while reading a key, then
    // `@object map_ident [key tokens] (value expression) remaining tokens` once a value is read.
    (@object $object:ident () ()) => {};
    (@object $object:ident [$($key:tt)+] ($value:expr) , $($rest:tt)*) => {
        let _ = $object.insert($($key)+, $value);
        $crate::__json_internal!(@object $object () ($($rest)*));
    };
    (@object $object:ident [$($key:tt)+] ($value:expr)) => {
        let _ = $object.insert($($key)+, $value);
    };
    (@object $object:ident [$($key:tt)+] ($value:expr) $unexpected:tt $($rest:tt)*) => {
        ::std::compile_error!("json!: expected ',' between object members")
    };
    (@object $object:ident ($($key:tt)+) (: null $($rest:tt)*)) => {
        $crate::__json_internal!(@object $object [$($key)+] ($crate::__json_internal!(null)) $($rest)*);
    };
    (@object $object:ident ($($key:tt)+) (: true $($rest:tt)*)) => {
        $crate::__json_internal!(@object $object [$($key)+] ($crate::__json_internal!(true)) $($rest)*);
    };
    (@object $object:ident ($($key:tt)+) (: false $($rest:tt)*)) => {
        $crate::__json_internal!(@object $object [$($key)+] ($crate::__json_internal!(false)) $($rest)*);
    };
    (@object $object:ident ($($key:tt)+) (: [$($array:tt)*] $($rest:tt)*)) => {
        $crate::__json_internal!(
            @object $object [$($key)+] ($crate::__json_internal!([$($array)*])) $($rest)*
        );
    };
    (@object $object:ident ($($key:tt)+) (: {$($map:tt)*} $($rest:tt)*)) => {
        $crate::__json_internal!(
            @object $object [$($key)+] ($crate::__json_internal!({$($map)*})) $($rest)*
        );
    };
    (@object $object:ident ($($key:tt)+) (: $value:expr , $($rest:tt)*)) => {
        $crate::__json_internal!(@object $object [$($key)+] ($crate::__json_internal!($value)) , $($rest)*);
    };
    (@object $object:ident ($($key:tt)+) (: $value:expr)) => {
        $crate::__json_internal!(@object $object [$($key)+] ($crate::__json_internal!($value)));
    };
    (@object $object:ident ($($key:tt)+) (:)) => {
        ::std::compile_error!("json!: missing value after ':'")
    };
    (@object $object:ident ($($key:tt)+) ()) => {
        ::std::compile_error!("json!: missing ':' and value after key")
    };
    (@object $object:ident () (: $($rest:tt)*)) => {
        ::std::compile_error!("json!: missing key before ':'")
    };
    (@object $object:ident ($($key:tt)*) (, $($rest:tt)*)) => {
        ::std::compile_error!("json!: unexpected ',' in object key")
    };
    (@object $object:ident () (($key:expr) : $($rest:tt)*)) => {
        $crate::__json_internal!(@object $object ($key) (: $($rest)*));
    };
    (@object $object:ident ($($key:tt)*) ($tt:tt $($rest:tt)*)) => {
        $crate::__json_internal!(@object $object ($($key)* $tt) ($($rest)*));
    };

    // ------------------------------------------------------------ entry points
    (null) => {
        $crate::Value::Null
    };
    (true) => {
        $crate::Value::Bool(true)
    };
    (false) => {
        $crate::Value::Bool(false)
    };
    ([]) => {
        $crate::Value::Array(::std::vec::Vec::new())
    };
    ([ $($tt:tt)+ ]) => {
        $crate::Value::Array($crate::__json_internal!(@array [] $($tt)+))
    };
    ({}) => {
        $crate::Value::Object($crate::Map::new())
    };
    ({ $($tt:tt)+ }) => {{
        // A prefixed name: a constant or static called `object` in the caller's scope would
        // turn a plain `object` binding into a pattern (hygiene does not cover items).
        let mut __vx_json_object = $crate::Map::new();
        $crate::__json_internal!(@object __vx_json_object () ($($tt)+));
        $crate::Value::Object(__vx_json_object)
    }};
    ($other:expr) => {
        $crate::Value::from($other)
    };
}

#[cfg(test)]
mod tests {
    use crate::{Map, Value, parse};

    #[test]
    fn literals_and_expressions() {
        assert_eq!(json!(null), Value::Null);
        assert_eq!(json!(true), Value::Bool(true));
        assert_eq!(json!(-1), Value::from(-1));
        assert_eq!(json!(1 + 2), Value::from(3));
        assert_eq!(json!("s"), Value::from("s"));
        assert_eq!(json!([]), Value::Array(vec![]));
        assert_eq!(json!({}), Value::Object(Map::new()));
        let inner = json!([1, 2]);
        assert_eq!(json!(inner.clone()), inner);
    }

    #[test]
    fn nested_documents_match_parsed_text() {
        let x = 7;
        let key = String::from("dyn");
        let v = json!({
            "a": [1, -2, 3.5, null, true, false, [], {}, [x, x * 2], {"k": "v"}],
            "b": { "c": { "d": [ { "e": null } ] } },
            key.clone(): "from variable",
            ("p".to_string() + "q"): x,
            "opt": Some(1),
            "none": Option::<i32>::None,
            "last": [1,],
        });
        let expected = parse(
            r#"{"a": [1, -2, 3.5, null, true, false, [], {}, [7, 14], {"k": "v"}],
                "b": {"c": {"d": [{"e": null}]}}, "dyn": "from variable", "pq": 7,
                "opt": 1, "none": null, "last": [1]}"#,
        )
        .unwrap();
        assert!(v.is_identical(&expected), "{v:?}");
    }

    /// Review finding: the object builder bound a plain `object` variable, so a constant or
    /// static named `object` in the caller's scope made `json!({...})` fail to compile.
    mod item_named_like_the_binding {
        #![allow(non_upper_case_globals)]
        use crate::Value;
        static object: u8 = 7;

        #[test]
        fn object_literal_still_builds() {
            let v = json!({"k": object});
            assert_eq!(v.get("k"), Some(&Value::from(7)));
        }
    }

    #[test]
    fn repeated_keys_last_wins() {
        let v = json!({"a": 1, "b": 2, "a": 3});
        assert_eq!(v.as_object().map(|m| m.keys().collect::<Vec<_>>()), Some(vec!["a", "b"]));
        assert_eq!(v.get("a"), Some(&Value::from(3)));
    }
}
