//! Which running pages a drawing keeps: each page it draws, and of those it holds behind, the
//! `keep` drawn last. A host lets every other page go.

/// A page a host runs. A page overtaken before it mounted draws nothing, so it is never kept.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize))]
#[cfg_attr(target_arch = "wasm32", serde(tag = "type", deny_unknown_fields))]
pub enum Running<P> {
    Waiting,
    /// `key` is the leaf it drew last; `seen` counts the host's drawings when it was last drawn.
    Mounted {
        key: u64,
        page: P,
        seen: u64,
    },
}

/// A leaf of a drawing: the key a host draws it under, and its page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize))]
#[cfg_attr(target_arch = "wasm32", serde(deny_unknown_fields))]
pub struct Wanted<P> {
    pub key: u64,
    pub page: P,
}

/// What becomes of one running page: drawn at `tiles[i]`, hidden at `behind[i]`, or let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Serialize))]
#[cfg_attr(target_arch = "wasm32", serde(tag = "type", content = "at"))]
pub enum Fate {
    Drawn(usize),
    Hidden(usize),
    Gone,
}

/// The fate of each of `running`, in its order. Each leaf of `tiles`, then of `behind`, takes the
/// first free mounted page that drew it last, else the first free mounted page of its page. Of
/// the pages taken behind, the `keep` drawn last are hidden and the rest are let go.
#[must_use]
pub fn kept<P: PartialEq>(
    running: &[Running<P>],
    tiles: &[Wanted<P>],
    behind: &[Wanted<P>],
    keep: usize,
) -> Vec<Fate> {
    let mut fates = vec![Fate::Gone; running.len()];
    let mut free: Vec<Option<(u64, &P, u64)>> = running
        .iter()
        .map(|r| match r {
            Running::Waiting => None,
            Running::Mounted { key, page, seen } => Some((*key, page, *seen)),
        })
        .collect();
    let mut take = |want: &Wanted<P>| -> Option<(usize, u64)> {
        let at = |same_key: bool| {
            free.iter().position(|f| {
                f.is_some_and(|(key, page, _)| *page == want.page && (!same_key || key == want.key))
            })
        };
        let i = at(true).or_else(|| at(false))?;
        free[i].take().map(|(_, _, seen)| (i, seen))
    };
    for (j, want) in tiles.iter().enumerate() {
        if let Some((i, _)) = take(want) {
            fates[i] = Fate::Drawn(j);
        }
    }
    let mut held: Vec<(usize, u64, usize)> = behind
        .iter()
        .enumerate()
        .filter_map(|(j, want)| take(want).map(|(i, seen)| (i, seen, j)))
        .collect();
    held.sort_by_key(|&(_, seen, _)| std::cmp::Reverse(seen));
    for (i, _, j) in held.into_iter().take(keep) {
        fates[i] = Fate::Hidden(j);
    }
    fates
}

/// `kept` over JSON, for the page's host (`web/src/shell/tiles.ts`): `{running, tiles, behind,
/// keep}` in, the fates out, `[{type: "Drawn" | "Hidden", at} | {type: "Gone"}]`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn running_kept(asked: &str) -> Result<String, wasm_bindgen::JsError> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        running: Vec<Running<String>>,
        tiles: Vec<Wanted<String>>,
        behind: Vec<Wanted<String>>,
        keep: usize,
    }
    let a: Asked = serde_json::from_str(asked)
        .map_err(|e| wasm_bindgen::JsError::new(&format!("running_kept: {e}")))?;
    serde_json::to_string(&kept(&a.running, &a.tiles, &a.behind, a.keep))
        .map_err(|e| wasm_bindgen::JsError::new(&format!("running_kept: {e}")))
}
