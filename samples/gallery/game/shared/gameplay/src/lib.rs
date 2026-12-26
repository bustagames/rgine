use rgine_module_api::{
    CommandV1, ModuleErrorV1, PhaseV1, StateV1, TickInputV1, TickOutputV1, Value, json,
};

pub fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or(0)
}
pub fn real(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.)
}
pub fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or(&[])
}
pub fn cell(value: &Value) -> [i64; 2] {
    [number(&value[0]), number(&value[1])]
}
pub fn cells(value: &Value) -> Vec<[i64; 2]> {
    array(value).iter().map(cell).collect()
}

fn open(input: &TickInputV1, previous: &Value) -> Value {
    let mut saves = input
        .scene_state
        .as_ref()
        .and_then(|value| value.get("saves"))
        .cloned()
        .or_else(|| previous.get("saves").cloned())
        .unwrap_or_else(|| json!({}));
    if saves.get("arcade").is_none() {
        saves["arcade"] = json!({"version":2,"completed":[]});
    }
    let data = input.data.as_deref().unwrap_or(&Value::Null);
    let levels = array(&data["levels"]);
    let count = levels.len() as i64;
    let mode = data["mode"].as_str().unwrap_or("");
    let reached = number(&saves["arcade"]["levels"][mode]).clamp(0, count.saturating_sub(1));
    let at = input
        .scene_state
        .as_ref()
        .and_then(|value| value.get("at"))
        .or_else(|| previous.get("at"))
        .map(number)
        .unwrap_or(reached)
        .clamp(0, reached);
    let level = levels.get(at as usize).cloned().unwrap_or(Value::Null);
    json!({"saves":saves,"at":at,"reached":reached,"count":count,"mode":mode,
        "title":data["title"],"goal":data["goal"],"help":data["help"],"level":level,
        "clock":0,"time":0,"hidden":{},"scenes":data["scenes"],"won":false,"lost":false,
        "done":false,"over":0,"reason":"Try again","summary":"","notice":level["name"],
        "noticeEnd":150,"counter":"","life":0,"tapped":true,"pressed":false,
        "holding":false,"key1":false,"key2":false,"key3":false,"aim":false,
        "fixed":true,"press":true,"drive":false})
}

fn leave(input: &TickInputV1, state: &mut Value) -> Option<(String, Value)> {
    let touch = input.action("touch_jump");
    let pressed = input.action("jump") || touch && !state["tapped"].as_bool().unwrap_or(false);
    state["pressed"] = json!(pressed);
    state["holding"] = json!(input.held("jump") || pressed || touch);
    state["tapped"] = json!(touch);
    let saves = state["saves"].clone();
    if input.action("Escape") {
        return Some(("menu".into(), json!({"saves":saves})));
    }
    let accept = input.action("start") || number(&state["over"]) > 30 && pressed;
    let mut at = number(&state["at"]);
    if input.action("level_prev") && at > 0 {
        at -= 1;
    } else if (input.action("level_next") && at < number(&state["reached"]))
        || (state["won"] == true && accept && at + 1 < number(&state["count"]))
    {
        at += 1;
    } else if state["won"] == true && accept {
        return Some(("menu".into(), json!({"saves":saves})));
    } else if !(input.action("restart") || state["lost"] == true && accept) {
        return None;
    }
    let scene = array(&state["scenes"])
        .get(at as usize)
        .and_then(Value::as_str)
        .unwrap_or_else(|| state["mode"].as_str().unwrap_or(""))
        .to_owned();
    Some((scene, json!({"saves":saves,"at":at})))
}

pub fn win(state: &mut Value, score: i64) -> Value {
    state["won"] = json!(true);
    let mode = state["mode"].as_str().unwrap_or("").to_owned();
    let reached = (number(&state["at"]) + 1)
        .min(number(&state["count"]) - 1)
        .max(number(&state["reached"]));
    state["reached"] = json!(reached);
    if state["saves"]["arcade"].get("levels").is_none() {
        state["saves"]["arcade"]["levels"] = json!({});
    }
    state["saves"]["arcade"]["levels"][&mode] = json!(reached);
    if number(&state["at"]) == number(&state["count"]) - 1
        && !array(&state["saves"]["arcade"]["completed"])
            .iter()
            .any(|value| value == &mode)
    {
        state["saves"]["arcade"]["completed"]
            .as_array_mut()
            .expect("completed")
            .push(json!(mode));
    }
    if state["saves"]["arcade"].get("best").is_none() {
        state["saves"]["arcade"]["best"] = json!({});
    }
    let key = format!("{}-{}", mode, number(&state["at"]));
    let best = state["saves"]["arcade"]["best"][&key]
        .as_i64()
        .map(|old| old.min(score))
        .unwrap_or(score);
    state["best"] = json!(best);
    state["saves"]["arcade"]["best"][&key] = json!(best);
    json!({"version":1,"games":state["saves"]})
}

pub fn texts(state: &mut Value) {
    let done = state["won"] == true || state["lost"] == true;
    state["done"] = json!(done);
    state["playing"] = json!(!done);
    if done {
        state["over"] = json!(number(&state["over"]) + 1);
    }
    state["result"] = if state["won"] == true {
        json!("Stage clear!")
    } else {
        state["reason"].clone()
    };
    state["more"] =
        json!(state["won"] == true && number(&state["at"]) + 1 < number(&state["count"]));
    state["levelText"] = if number(&state["count"]) == 1 {
        json!("")
    } else {
        json!(format!(
            "{} / {}",
            number(&state["at"]) + 1,
            number(&state["count"])
        ))
    };
    state["canPrev"] = json!(number(&state["at"]) > 0);
    state["canNext"] = json!(number(&state["at"]) < number(&state["reached"]));
    state["message"] = json!(number(&state["clock"]) < number(&state["noticeEnd"]) && !done);
    for index in 1..7 {
        state[format!("life{index}")] = json!(index <= number(&state["life"]));
    }
}

pub fn update(
    input: TickInputV1,
    state: StateV1,
    game: fn(TickInputV1, Value) -> Result<TickOutputV1, ModuleErrorV1>,
    level_scenes: bool,
) -> Result<TickOutputV1, ModuleErrorV1> {
    let mut state = state.into_value();
    if input.phase == PhaseV1::Enter {
        state = open(&input, &state);
    }
    if input.phase != PhaseV1::Step
        && let Some(data) = &input.data
    {
        state["title"] = data["title"].clone();
        state["goal"] = data["goal"].clone();
        state["help"] = data["help"].clone();
    }
    if level_scenes && input.phase == PhaseV1::Step && state["elsewhere"] == true {
        let at = number(&state["at"]) as usize;
        let scene = array(&state["scenes"])
            .get(at)
            .and_then(Value::as_str)
            .unwrap_or("leap")
            .to_owned();
        let next_state = json!({"saves":state["saves"],"at":at});
        let mut output = TickOutputV1::state(state);
        output.request(CommandV1::SceneState(next_state))?;
        output.request(CommandV1::Transition(scene))?;
        return Ok(output);
    }
    if let Some((scene, next_state)) = leave(&input, &mut state) {
        let mut output = TickOutputV1::state(state);
        output.request(CommandV1::SceneState(next_state))?;
        output.request(CommandV1::Transition(scene))?;
        return Ok(output);
    }
    game(input, state)
}
