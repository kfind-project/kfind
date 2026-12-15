use js_sys::{Object, Reflect, Uint8Array};
use kfind::{Engine, ResourceBundle};
use wasm_bindgen::{JsCast, JsError, JsValue};

#[cfg(target_arch = "wasm32")]
pub fn node_sha256() -> Option<impl Fn(&[u8]) -> Option<[u8; 32]>> {
    use js_sys::{Array, Function, WebAssembly::Memory};
    let process = Reflect::get(&js_sys::global(), &"process".into()).ok()?;
    let builtin = Reflect::get(&process, &"getBuiltinModule".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?;
    let crypto = Reflect::apply(&builtin, &process, &Array::of1(&"node:crypto".into())).ok()?;
    let hash = Reflect::get(&crypto, &"hash".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?;
    let memory = wasm_bindgen::memory().dyn_into::<Memory>().ok()?;
    Some(move |section: &[u8]| {
        // The synchronous builtin consumes the view before returning. Reacquire
        // the buffer after any intervening growth of the WebAssembly memory.
        let start = u32::try_from(section.as_ptr().addr()).ok()?;
        let len = u32::try_from(section.len()).ok()?;
        let bytes = Uint8Array::new_with_byte_offset_and_length(&memory.buffer(), start, len);
        let args = Array::of3(&"sha256".into(), &bytes, &"buffer".into());
        let result = Reflect::apply(&hash, &crypto, &args)
            .ok()?
            .dyn_into::<Uint8Array>()
            .ok()?;
        result.to_vec().try_into().ok()
    })
}

const RESOURCE_FIELDS: [&str; 4] = [
    "component",
    "enrichedPredicates",
    "fullPos",
    "predicateFrames",
];

pub fn engine_from_resources(value: JsValue) -> Result<Engine, JsError> {
    let object = value
        .dyn_ref::<Object>()
        .ok_or_else(|| resource_error("expected an object"))?;
    validate_resource_fields(object)?;

    let full_pos = optional_bytes(object, "fullPos")?;
    let enriched_predicates = optional_string(object, "enrichedPredicates")?;
    let component = optional_bytes(object, "component")?;

    let mut engine = Engine::with_resources(ResourceBundle {
        full_pos: full_pos.as_deref(),
        enriched_predicates: enriched_predicates.as_deref(),
        component,
    })
    .map_err(super::initialization_error)?;
    if let Some(frames) = optional_bytes(object, "predicateFrames")? {
        engine
            .load_predicate_frames(&frames)
            .map_err(super::initialization_error)?;
    }
    Ok(engine)
}

fn validate_resource_fields(object: &Object) -> Result<(), JsError> {
    for key in Object::keys(object).iter() {
        let key = key
            .as_string()
            .ok_or_else(|| resource_error("resource keys must be strings"))?;
        if RESOURCE_FIELDS.binary_search(&key.as_str()).is_err() {
            return Err(resource_error(&format!("unknown field `{key}`")));
        }
    }
    Ok(())
}

fn optional_bytes(object: &Object, field: &str) -> Result<Option<Vec<u8>>, JsError> {
    let value = Reflect::get(object, &JsValue::from_str(field))
        .map_err(|_| resource_error(&format!("failed to read `{field}`")))?;
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    value
        .dyn_into::<Uint8Array>()
        .map(|bytes| Some(bytes.to_vec()))
        .map_err(|_| resource_error(&format!("`{field}` must be a Uint8Array")))
}

fn optional_string(object: &Object, field: &str) -> Result<Option<String>, JsError> {
    let value = Reflect::get(object, &JsValue::from_str(field))
        .map_err(|_| resource_error(&format!("failed to read `{field}`")))?;
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    value
        .as_string()
        .map(Some)
        .ok_or_else(|| resource_error(&format!("`{field}` must be a string")))
}

fn resource_error(message: &str) -> JsError {
    JsError::new(&format!("invalid kfind resources: {message}"))
}
