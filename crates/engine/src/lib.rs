//! L4: the session. Everything the app does is a command run here.
//!
//! Commands: `doc.clear`, `svg.import` (SVG text; one item and layer per colour), `op.cut`, `op.fill`, `op.raster`, `layer.op <layer> cut|fill`,
//! `machine.dialect`, `import.dpi`, `svg.inspect`, `project.import` / `project.export`, `machine.compact on|off`, `machine.builtin <id>`, `machine.origin lower-left|lower-right|upper-left|upper-right|centre`, `preset.builtin <id>`, `profiles.list`, `machine.size W H`, `machine.limits S_MAX FEED RAPID`, `op.clear`, `op.set <i> <field> <value>`, `op.remove <i>`, `op.move <i> up|down`, `item.move|place|size|rotate|flip|layer|delete|duplicate <id> …`, `machine.import` / `machine.export <name>`, `preset.apply` / `preset.export <name>`, `gcode.estimate`,
//! `gcode.export`, `gcode.export_here` (the head position at start becomes the origin), `edit.undo`, `edit.redo`. Every command that changes the
//! document can be undone; a failing command changes nothing.

use doc::{Document, Operation, OperationKind};

#[derive(Debug, PartialEq)]
pub enum CommandError {
    Unknown(String),
    MissingArgument(&'static str),
    BadArgument(String),
    Failed(String),
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(id) => write!(f, "unknown command '{id}'"),
            Self::MissingArgument(id) => write!(f, "command '{id}' needs an argument"),
            Self::BadArgument(m) | Self::Failed(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for CommandError {}

#[derive(Debug, PartialEq)]
pub enum Output {
    None,
    Text(String),
}

/// How many changes can be undone.
const HISTORY_LIMIT: usize = 50;

const CHANGING: &[&str] = &[
    "doc.clear",
    "svg.import",
    "op.cut",
    "op.fill",
    "op.raster",
    "machine.dialect",
    "machine.import",
    "machine.origin",
    "machine.builtin",
    "machine.compact",
    "machine.size",
    "machine.limits",
    "layer.op",
    "op.clear",
    "op.set",
    "op.remove",
    "op.move",
    "item.move",
    "item.place",
    "item.size",
    "item.rotate",
    "item.flip",
    "item.layer",
    "item.delete",
    "item.duplicate",
    "group.move",
    "group.scale",
    "group.rotate",
    "group.delete",
    "preset.apply",
    "preset.builtin",
    "project.import",
];

#[derive(Default)]
pub struct Session {
    pub document: Document,
    /// Resolution and curve tolerance for the next SVG import.
    pub import_options: import::ImportOptions,
    /// Name of the next import (the browser's root node it hangs under); empty gives "import".
    pub import_name: String,
    undo: Vec<Document>,
    redo: Vec<Document>,
    /// The `op.set` that ran last; repeating it (a drag) replaces it in the history.
    coalesce: Option<String>,
}

impl Session {
    /// Load a PNG, JPEG or PGM image and place it with its lower-left corner at (`x_mm`, `y_mm`).
    pub fn load_image(
        &mut self,
        data: &[u8],
        x_mm: f64,
        y_mm: f64,
        width_mm: f64,
    ) -> Result<(), CommandError> {
        if !x_mm.is_finite() || !y_mm.is_finite() || !width_mm.is_finite() || width_mm <= 0.0 {
            return Err(CommandError::BadArgument(
                "image position must be finite and width positive".into(),
            ));
        }
        let bitmap = import::decode_image(data).map_err(|e| CommandError::Failed(e.to_string()))?;
        let before = self.document.clone();
        let id = self.document.next_id();
        let source = self.document.unique_source(&self.import_name);
        self.document.images.push(doc::Image {
            id,
            name: "image".to_owned(),
            source,
            bitmap: std::sync::Arc::new(bitmap),
            x_mm,
            y_mm,
            width_mm,
            rotation_deg: 0.0,
        });
        self.record(before);
        Ok(())
    }

    /// The size an SVG would get with the current options, without importing it.
    /// `needs_dpi` tells the caller to let the user confirm the resolution first.
    pub fn inspect_svg(&self, text: &str) -> Result<import::SvgInfo, CommandError> {
        import::parse_svg_with(text, &self.import_options)
            .map(|(_, info)| info)
            .map_err(|e| CommandError::Failed(e.to_string()))
    }

    fn record(&mut self, before: Document) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.undo.push(before);
        self.redo.clear();
        self.coalesce = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn run(&mut self, id: &str, arg: Option<&str>) -> Result<Output, CommandError> {
        match id {
            "edit.undo" => {
                self.coalesce = None;
                let previous = self.undo.pop().ok_or_else(|| nothing_to("undo"))?;
                self.redo
                    .push(std::mem::replace(&mut self.document, previous));
                Ok(Output::None)
            }
            "edit.redo" => {
                self.coalesce = None;
                let next = self.redo.pop().ok_or_else(|| nothing_to("redo"))?;
                self.undo.push(std::mem::replace(&mut self.document, next));
                Ok(Output::None)
            }
            _ if CHANGING.contains(&id) => {
                let before = self.document.clone();
                let key = coalesce_key(id, arg);
                let repeat = key.is_some() && key == self.coalesce;
                match self.dispatch(id, arg) {
                    Ok(out) => {
                        if !repeat {
                            self.record(before);
                        }
                        self.coalesce = key;
                        Ok(out)
                    }
                    Err(e) => {
                        self.document = before;
                        Err(e)
                    }
                }
            }
            _ => self.dispatch(id, arg),
        }
    }

    fn operation_mut(&mut self, index: usize) -> Result<&mut Operation, CommandError> {
        self.document
            .operations
            .get_mut(index)
            .ok_or_else(|| CommandError::BadArgument(format!("there is no operation {index}")))
    }

    /// `group.move ids dx dy`, `group.scale ids px py factor`, `group.rotate ids px py degrees`,
    /// `group.delete ids`; `ids` is a comma-separated list of item ids.
    fn group_command(&mut self, id: &str, arg: Option<&str>) -> Result<Output, CommandError> {
        let arg = arg.ok_or(CommandError::MissingArgument("group command"))?;
        let mut it = arg.split_whitespace();
        let bad = || CommandError::BadArgument("expected: ids and numbers".into());
        let ids: Vec<u32> = it
            .next()
            .ok_or_else(bad)?
            .split(',')
            .map(|v| v.parse().ok())
            .collect::<Option<_>>()
            .ok_or_else(bad)?;
        let numbers: Vec<f64> = it
            .map(|v| {
                v.parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite() && x.abs() <= 1.0e6)
            })
            .collect::<Option<_>>()
            .ok_or_else(|| CommandError::BadArgument("expected finite numbers".into()))?;
        if ids.is_empty() {
            return Err(bad());
        }
        for id in &ids {
            if !self.document.has(*id) {
                return Err(CommandError::BadArgument(format!("there is no item {id}")));
            }
        }
        let wanted = match id {
            "group.move" => 2,
            "group.delete" => 0,
            "group.scale" | "group.rotate" => 3,
            other => return Err(CommandError::Unknown(other.to_owned())),
        };
        if numbers.len() != wanted {
            return Err(CommandError::BadArgument(format!(
                "expected {wanted} numbers"
            )));
        }
        if id == "group.delete" {
            self.document.items.retain(|i| !ids.contains(&i.id));
            self.document.images.retain(|i| !ids.contains(&i.id));
            return Ok(Output::None);
        }
        let pivot = [
            numbers.first().copied().unwrap_or(0.0),
            numbers.get(1).copied().unwrap_or(0.0),
        ];
        let last = numbers.last().copied().unwrap_or(0.0);
        if id == "group.scale" && !(0.001..=1000.0).contains(&last) {
            return Err(CommandError::BadArgument("factor is 0.001 to 1000".into()));
        }
        for image in self
            .document
            .images
            .iter_mut()
            .filter(|i| ids.contains(&i.id))
        {
            match id {
                "group.move" => {
                    image.x_mm += pivot[0];
                    image.y_mm += pivot[1];
                }
                "group.scale" => {
                    image.scale_about(pivot, last);
                    if image.width_mm > 100_000.0 {
                        return Err(CommandError::BadArgument(
                            "size must be between 0 and 100000 mm".into(),
                        ));
                    }
                }
                _ => image.rotate_about(pivot, last),
            }
        }
        for item in self
            .document
            .items
            .iter_mut()
            .filter(|i| ids.contains(&i.id))
        {
            match id {
                "group.move" => {
                    item.transform.x += pivot[0];
                    item.transform.y += pivot[1];
                }
                "group.scale" => {
                    item.scale_about(pivot, last);
                    let big = item
                        .size()
                        .is_some_and(|(w, h)| w > 100_000.0 || h > 100_000.0);
                    if big {
                        return Err(CommandError::BadArgument(
                            "size must be between 0 and 100000 mm".into(),
                        ));
                    }
                }
                _ => item.rotate_about(pivot, last),
            }
        }
        Ok(Output::None)
    }

    /// The `item.*` commands on a placed image. Its height follows its width, so `item.size`
    /// uses the width only.
    fn image_command(
        &mut self,
        image_id: u32,
        id: &str,
        rest: &[&str],
        numbers: impl Fn(usize) -> Result<Vec<f64>, CommandError>,
    ) -> Result<Output, CommandError> {
        let image = self
            .document
            .image_mut(image_id)
            .ok_or_else(|| CommandError::BadArgument("there is no image".into()))?;
        match id {
            "item.move" => {
                let v = numbers(2)?;
                image.x_mm += v[0];
                image.y_mm += v[1];
            }
            "item.place" => {
                let v = numbers(2)?;
                image.place(v[0], v[1]);
            }
            "item.size" => {
                let v = numbers(2)?;
                if v[0] > 100_000.0 || !image.set_width(v[0]) {
                    return Err(CommandError::BadArgument(
                        "size must be between 0 and 100000 mm".into(),
                    ));
                }
            }
            "item.rotate" => {
                let c = image.centre();
                image.rotation_deg = numbers(1)?[0];
                image.set_centre(c);
            }
            "item.delete" => {
                if !rest.is_empty() {
                    return Err(CommandError::BadArgument("expected: id".into()));
                }
                self.document.images.retain(|i| i.id != image_id);
            }
            _ => return Err(CommandError::Failed("the image cannot do that".to_owned())),
        }
        Ok(Output::None)
    }

    /// Ends a drag: the next transform starts a new undo step even on the same items.
    pub fn end_gesture(&mut self) {
        self.coalesce = None;
    }

    fn item_command(&mut self, id: &str, arg: Option<&str>) -> Result<Output, CommandError> {
        let arg = arg.ok_or(CommandError::MissingArgument("item command"))?;
        let mut it = arg.split_whitespace();
        let bad = || CommandError::BadArgument("expected: item id and arguments".into());
        let item_id: u32 = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
        let rest: Vec<&str> = it.collect();
        let numbers = |n: usize| -> Result<Vec<f64>, CommandError> {
            let v: Vec<f64> = rest
                .iter()
                .map(|v| {
                    v.parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite() && x.abs() <= 1.0e6)
                })
                .collect::<Option<_>>()
                .ok_or_else(|| CommandError::BadArgument("expected finite numbers".into()))?;
            if v.len() == n {
                Ok(v)
            } else {
                Err(CommandError::BadArgument(format!("expected {n} numbers")))
            }
        };
        if self.document.image(item_id).is_some() {
            return self.image_command(item_id, id, &rest, numbers);
        }
        let index = self
            .document
            .items
            .iter()
            .position(|i| i.id == item_id)
            .ok_or_else(|| CommandError::BadArgument(format!("there is no item {item_id}")))?;
        let item = &mut self.document.items[index];
        match id {
            "item.move" => {
                let v = numbers(2)?;
                item.transform.x += v[0];
                item.transform.y += v[1];
            }
            "item.place" => {
                let v = numbers(2)?;
                item.place(v[0], v[1]);
            }
            "item.size" => {
                let v = numbers(2)?;
                if v[0] <= 0.0 || v[1] <= 0.0 || v[0] > 100_000.0 || v[1] > 100_000.0 {
                    return Err(CommandError::BadArgument(
                        "size must be between 0 and 100000 mm".into(),
                    ));
                }
                if !item.set_size(v[0], v[1]) {
                    return Err(CommandError::Failed(
                        "this item has no extent to scale".into(),
                    ));
                }
            }
            "item.rotate" => item.set_rotation(numbers(1)?[0]),
            "item.flip" => match rest.as_slice() {
                ["x"] => item.flip(true),
                ["y"] => item.flip(false),
                _ => return Err(CommandError::BadArgument("expected: id x | y".into())),
            },
            "item.layer" => {
                item.layer = match rest.as_slice() {
                    [n] => n
                        .parse::<u32>()
                        .ok()
                        .filter(|n| *n < 1000)
                        .ok_or_else(|| CommandError::BadArgument("layer is 0 to 999".into()))?,
                    _ => return Err(CommandError::BadArgument("expected: id layer".into())),
                };
            }
            "item.delete" => {
                self.document.items.remove(index);
            }
            "item.duplicate" => {
                let mut copy = item.clone();
                copy.id = self.document.next_id();
                copy.transform.x += 5.0;
                copy.transform.y += 5.0;
                self.document.items.push(copy);
            }
            other => return Err(CommandError::Unknown(other.to_owned())),
        }
        Ok(Output::None)
    }

    fn dispatch(&mut self, id: &str, arg: Option<&str>) -> Result<Output, CommandError> {
        match id {
            "doc.clear" => {
                self.document = Document::default();
                Ok(Output::None)
            }
            "svg.import" => {
                let text = arg.ok_or(CommandError::MissingArgument("svg.import"))?;
                let (elements, info) = import::parse_svg_elements(text, &self.import_options)
                    .map_err(|e| CommandError::Failed(e.to_string()))?;
                // A new import goes to the right of what is already there instead of on top of it.
                let shift = self.document.free_x();
                let source = self.document.unique_source(&self.import_name);
                // One item per drawn element, named by its SVG `id` (else its tag).
                for e in elements {
                    let name = if e.id.is_empty() {
                        e.tag.clone()
                    } else {
                        e.id.clone()
                    };
                    let layer = self.document.layer_for_colour(&e.colour);
                    let id = self.document.add_item(&name, e.paths);
                    if let Some(item) = self.document.item_mut(id) {
                        item.group = e.group.clone();
                        item.source = source.clone();
                        item.layer = layer;
                        item.transform.x += shift;
                    }
                }
                Ok(Output::Text(describe(&info, self.import_options.dpi)))
            }
            "svg.inspect" => {
                let text = arg.ok_or(CommandError::MissingArgument("svg.inspect"))?;
                let info = self.inspect_svg(text)?;
                Ok(Output::Text(describe(&info, self.import_options.dpi)))
            }
            "import.dpi" => {
                let dpi = arg
                    .and_then(|a| a.trim().parse::<f64>().ok())
                    .filter(|d| d.is_finite() && (1.0..=10_000.0).contains(d))
                    .ok_or_else(|| {
                        CommandError::BadArgument("expected: dpi between 1 and 10000".into())
                    })?;
                self.import_options.dpi = dpi;
                Ok(Output::None)
            }
            "op.cut" => {
                let arg = arg.ok_or(CommandError::MissingArgument("op.cut"))?;
                let mut op = parse_cut(arg)?;
                op.colour = self.document.next_operation_colour();
                io::validate_operation(&op, &self.document.machine)
                    .map_err(|e| CommandError::BadArgument(e.to_string()))?;
                self.document.operations.push(op);
                Ok(Output::None)
            }
            "op.fill" => {
                let arg = arg.ok_or(CommandError::MissingArgument("op.fill"))?;
                let mut op = parse_fill(arg)?;
                op.colour = self.document.next_operation_colour();
                io::validate_operation(&op, &self.document.machine)
                    .map_err(|e| CommandError::BadArgument(e.to_string()))?;
                self.document.operations.push(op);
                Ok(Output::None)
            }
            "machine.dialect" => {
                let name = arg.ok_or(CommandError::MissingArgument("machine.dialect"))?;
                self.document.machine.dialect =
                    doc::Dialect::from_name(name.trim()).ok_or_else(|| {
                        CommandError::BadArgument("expected: grbl | marlin | smoothieware".into())
                    })?;
                Ok(Output::None)
            }
            "op.raster" => {
                let arg = arg.ok_or(CommandError::MissingArgument("op.raster"))?;
                let mut op = parse_raster(arg)?;
                op.colour = self.document.next_operation_colour();
                io::validate_operation(&op, &self.document.machine)
                    .map_err(|e| CommandError::BadArgument(e.to_string()))?;
                self.document.operations.push(op);
                Ok(Output::None)
            }
            "profiles.list" => Ok(Output::Text(format!(
                "machines: {}\npresets: {}",
                project::builtin_machine_ids().join(" "),
                project::builtin_preset_ids().join(" ")
            ))),
            "machine.compact" => {
                self.document.machine.compact = match arg
                    .ok_or(CommandError::MissingArgument("machine.compact"))?
                    .trim()
                {
                    "on" => true,
                    "off" => false,
                    _ => return Err(CommandError::BadArgument("expected: on | off".into())),
                };
                Ok(Output::None)
            }
            "machine.builtin" => {
                let id = arg.ok_or(CommandError::MissingArgument("machine.builtin"))?;
                let (_, machine) = project::builtin_machine(id.trim())
                    .map_err(|e| CommandError::Failed(e.to_string()))?;
                let origin = self.document.machine.origin;
                self.document.machine = doc::Machine { origin, ..machine };
                Ok(Output::None)
            }
            "machine.origin" => {
                let name = arg.ok_or(CommandError::MissingArgument("machine.origin"))?;
                self.document.machine.origin = doc::Origin::from_name(name.trim())
                    .ok_or_else(|| CommandError::Failed(format!("unknown origin '{name}'")))?;
                Ok(Output::None)
            }
            "preset.builtin" => {
                let id = arg.ok_or(CommandError::MissingArgument("preset.builtin"))?;
                let preset = project::builtin_preset(id.trim())
                    .map_err(|e| CommandError::Failed(e.to_string()))?;
                self.document.operations = preset.operations;
                // A preset's operations are shown in the colours new ones would take.
                for (n, op) in self.document.operations.iter_mut().enumerate() {
                    op.colour = doc::OPERATION_COLOURS[n % doc::OPERATION_COLOURS.len()];
                }
                Ok(Output::None)
            }
            "op.set" => {
                let arg = arg.ok_or(CommandError::MissingArgument("op.set"))?;
                let (index, field, value) = parse_set(arg)?;
                let machine = self.document.machine.clone();
                let op = self.operation_mut(index)?;
                set_field(op, field, &value)?;
                io::validate_operation(op, &machine)
                    .map_err(|e| CommandError::BadArgument(e.to_string()))?;
                Ok(Output::None)
            }
            "op.remove" => {
                let index = parse_index(arg, "op.remove")?;
                self.operation_mut(index)?;
                self.document.operations.remove(index);
                Ok(Output::None)
            }
            "op.move" => {
                let bad = || CommandError::BadArgument("expected: index up | down".into());
                let arg = arg.ok_or(CommandError::MissingArgument("op.move"))?;
                let mut it = arg.split_whitespace();
                let index: usize = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
                let to = match it.next() {
                    Some("up") => index.checked_sub(1),
                    Some("down") => Some(index + 1),
                    _ => return Err(bad()),
                };
                self.operation_mut(index)?;
                let to = to
                    .filter(|t| *t < self.document.operations.len())
                    .ok_or_else(|| {
                        CommandError::Failed("the operation cannot move further".into())
                    })?;
                self.document.operations.swap(index, to);
                Ok(Output::None)
            }
            "item.move" | "item.place" | "item.size" | "item.rotate" | "item.flip"
            | "item.layer" | "item.delete" | "item.duplicate" => self.item_command(id, arg),
            "group.move" | "group.scale" | "group.rotate" | "group.delete" => {
                self.group_command(id, arg)
            }
            "layer.op" => {
                let bad = || CommandError::BadArgument("expected: layer cut|fill".into());
                let arg = arg.ok_or(CommandError::MissingArgument("layer.op"))?;
                let mut it = arg.split_whitespace();
                let layer: u32 = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|l| *l <= doc::MAX_LAYER)
                    .ok_or_else(bad)?;
                let kind = match it.next() {
                    Some("cut") => OperationKind::Cut,
                    Some("fill") => OperationKind::Fill,
                    _ => return Err(bad()),
                };
                if it.next().is_some() {
                    return Err(bad());
                }
                let op = Operation {
                    kind,
                    layer,
                    ..Operation::default()
                };
                io::validate_operation(&op, &self.document.machine)
                    .map_err(|e| CommandError::BadArgument(e.to_string()))?;
                self.document.operations.push(op);
                Ok(Output::None)
            }
            "op.clear" => {
                self.document.operations.clear();
                Ok(Output::None)
            }
            "machine.size" => {
                let bad = || CommandError::BadArgument("expected: width_mm height_mm".into());
                let arg = arg.ok_or(CommandError::MissingArgument("machine.size"))?;
                let mut it = arg.split_whitespace().map(str::parse::<f64>);
                let (Some(Ok(w)), Some(Ok(h)), None) = (it.next(), it.next(), it.next()) else {
                    return Err(bad());
                };
                if !(w.is_finite()
                    && h.is_finite()
                    && w > 0.0
                    && h > 0.0
                    && w <= 100_000.0
                    && h <= 100_000.0)
                {
                    return Err(bad());
                }
                self.document.machine.width_mm = w;
                self.document.machine.height_mm = h;
                Ok(Output::None)
            }
            "machine.limits" => {
                let bad = || {
                    CommandError::BadArgument("expected: s_max max_feed_mm_min rapid_mm_min".into())
                };
                let arg = arg.ok_or(CommandError::MissingArgument("machine.limits"))?;
                let mut it = arg.split_whitespace();
                let (Some(s), Some(f), Some(r), None) =
                    (it.next(), it.next(), it.next(), it.next())
                else {
                    return Err(bad());
                };
                let s: u32 = s.parse().map_err(|_| bad())?;
                let (Ok(f), Ok(r)) = (f.parse::<f64>(), r.parse::<f64>()) else {
                    return Err(bad());
                };
                let ok = |v: f64| v.is_finite() && v > 0.0 && v <= 1_000_000.0;
                if s == 0 || s > 1_000_000 || !ok(f) || !ok(r) {
                    return Err(bad());
                }
                let m = &mut self.document.machine;
                m.s_max = s;
                m.max_feed_mm_min = f;
                m.rapid_mm_min = r;
                Ok(Output::None)
            }
            "machine.import" => {
                let text = arg.ok_or(CommandError::MissingArgument("machine.import"))?;
                let (_, machine) = project::machine_from_str(text)
                    .map_err(|e| CommandError::Failed(e.to_string()))?;
                self.document.machine = machine;
                Ok(Output::None)
            }
            "machine.export" => {
                let name = arg.ok_or(CommandError::MissingArgument("machine.export"))?;
                project::machine_to_string(name, &self.document.machine)
                    .map(Output::Text)
                    .map_err(|e| CommandError::Failed(e.to_string()))
            }
            // Replaces the operation list with the preset's operations.
            "preset.apply" => {
                let text = arg.ok_or(CommandError::MissingArgument("preset.apply"))?;
                let preset = project::preset_from_str(text)
                    .map_err(|e| CommandError::Failed(e.to_string()))?;
                self.document.operations = preset.operations;
                // A preset's operations are shown in the colours new ones would take.
                for (n, op) in self.document.operations.iter_mut().enumerate() {
                    op.colour = doc::OPERATION_COLOURS[n % doc::OPERATION_COLOURS.len()];
                }
                Ok(Output::None)
            }
            "preset.export" => {
                let name = arg.ok_or(CommandError::MissingArgument("preset.export"))?;
                project::preset_to_string(&project::Preset {
                    name: name.to_string(),
                    operations: self.document.operations.clone(),
                })
                .map(Output::Text)
                .map_err(|e| CommandError::Failed(e.to_string()))
            }
            "project.export" => project::to_string(&self.document)
                .map(Output::Text)
                .map_err(|e| CommandError::Failed(e.to_string())),
            "project.import" => {
                let text = arg.ok_or(CommandError::MissingArgument("project.import"))?;
                self.document =
                    project::from_str(text).map_err(|e| CommandError::Failed(e.to_string()))?;
                Ok(Output::None)
            }
            "gcode.estimate" => io::estimate_seconds(&self.document)
                .map(|s| Output::Text(format!("{s:.1}")))
                .map_err(|e| CommandError::Failed(e.to_string())),
            "gcode.export" => io::gcode(&self.document)
                .map(Output::Text)
                .map_err(|e| CommandError::Failed(e.to_string())),
            "gcode.export_here" => io::gcode_from_here(&self.document)
                .map(Output::Text)
                .map_err(|e| CommandError::Failed(e.to_string())),
            other => Err(CommandError::Unknown(other.to_string())),
        }
    }
}

/// Repeating `op.set` on one field, or one transform command on one item (a drag), counts as one change.
fn coalesce_key(id: &str, arg: Option<&str>) -> Option<String> {
    let mut it = arg?.split_whitespace();
    match id {
        "op.set" => Some(format!("{id} {} {}", it.next()?, it.next()?)),
        "item.move" | "item.place" | "item.size" | "item.rotate" | "group.move" | "group.scale"
        | "group.rotate" => Some(format!("{id} {}", it.next()?)),
        _ => None,
    }
}

fn parse_index(arg: Option<&str>, id: &'static str) -> Result<usize, CommandError> {
    arg.ok_or(CommandError::MissingArgument(id))?
        .trim()
        .parse()
        .map_err(|_| CommandError::BadArgument("expected: operation index".into()))
}

fn parse_set(arg: &str) -> Result<(usize, &str, Vec<&str>), CommandError> {
    let bad = || CommandError::BadArgument("expected: index field value".into());
    let mut it = arg.split_whitespace();
    let index = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let field = it.next().ok_or_else(bad)?;
    let value: Vec<&str> = it.collect();
    if value.is_empty() {
        return Err(bad());
    }
    Ok((index, field, value))
}

/// Fields: name, colour (#rrggbb), preset (a name, or - for none), items (ids comma separated, or -), power, feed, passes, spacing, angle, overscan, contrast, brightness, direction (bidirectional | unidirectional),
/// dither (threshold N | floyd | grayscale).
fn set_field(op: &mut Operation, field: &str, value: &[&str]) -> Result<(), CommandError> {
    let number = || -> Result<f64, CommandError> {
        value
            .first()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| CommandError::BadArgument(format!("{field} needs a number")))
    };
    match field {
        "power" => op.power_percent = number()?,
        "feed" => op.feed_mm_min = number()?,
        "passes" => {
            op.passes = value
                .first()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| CommandError::BadArgument("passes needs a whole number".into()))?;
        }
        "spacing" => op.spacing_mm = number()?,
        "angle" => op.angle_deg = number()?,
        "overscan" => op.overscan_mm = number()?,
        "contrast" => {
            op.contrast = number()
                .ok()
                .filter(|c| (-100.0..=100.0).contains(c))
                .ok_or_else(|| CommandError::BadArgument("contrast is -100 to 100".into()))?;
        }
        "brightness" => {
            op.brightness = number()
                .ok()
                .filter(|c| (-100.0..=100.0).contains(c))
                .ok_or_else(|| CommandError::BadArgument("brightness is -100 to 100".into()))?;
        }
        "name" => op.name = value.join(" "),
        "colour" => {
            op.colour = value
                .first()
                .and_then(|v| doc::parse_hex_colour(v))
                .ok_or_else(|| CommandError::BadArgument("colour is #rrggbb".into()))?;
        }
        "preset" => {
            op.preset = if value == ["-"] {
                String::new()
            } else {
                value.join(" ")
            }
        }
        "items" => {
            op.items = if value == ["-"] {
                Vec::new()
            } else {
                value
                    .first()
                    .map(|v| {
                        v.split(',')
                            .map(str::parse)
                            .collect::<Result<Vec<u32>, _>>()
                    })
                    .and_then(Result::ok)
                    .ok_or_else(|| {
                        CommandError::BadArgument("items: item ids, comma separated".into())
                    })?
            };
        }
        "layer" => {
            op.layer = value
                .first()
                .and_then(|v| v.parse().ok())
                .filter(|n| *n < 1000)
                .ok_or_else(|| CommandError::BadArgument("layer is 0 to 999".into()))?;
        }
        "direction" => {
            op.bidirectional = match value {
                ["bidirectional"] => true,
                ["unidirectional"] => false,
                _ => {
                    return Err(CommandError::BadArgument(
                        "expected: bidirectional | unidirectional".into(),
                    ))
                }
            }
        }
        "dither" => {
            op.dither = match value {
                ["floyd"] => doc::Dither::FloydSteinberg,
                ["grayscale"] => doc::Dither::Grayscale,
                ["threshold", level] => doc::Dither::Threshold(
                    level
                        .parse()
                        .map_err(|_| CommandError::BadArgument("threshold needs 0-255".into()))?,
                ),
                _ => {
                    return Err(CommandError::BadArgument(
                        "expected: threshold N | floyd | grayscale".into(),
                    ))
                }
            }
        }
        other => {
            return Err(CommandError::BadArgument(format!(
                "unknown operation field '{other}'"
            )))
        }
    }
    Ok(())
}

/// `needs_dpi=true width_mm=100.000 height_mm=50.000 dpi=96`
fn describe(info: &import::SvgInfo, dpi: f64) -> String {
    format!(
        "needs_dpi={} width_mm={:.3} height_mm={:.3} dpi={dpi}",
        info.needs_dpi, info.width_mm, info.height_mm
    )
}

fn nothing_to(what: &str) -> CommandError {
    CommandError::Failed(format!("there is nothing to {what}"))
}

fn parse_cut(arg: &str) -> Result<Operation, CommandError> {
    let bad = || CommandError::BadArgument("expected: power_percent feed_mm_min passes".into());
    let mut it = arg.split_whitespace();
    let power = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let feed = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let passes = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    if it.next().is_some() {
        return Err(bad());
    }
    Ok(Operation {
        kind: OperationKind::Cut,
        power_percent: power,
        feed_mm_min: feed,
        passes,
        ..Operation::default()
    })
}

fn parse_raster(arg: &str) -> Result<Operation, CommandError> {
    let bad = || {
        CommandError::BadArgument(
            "expected: power_percent feed_mm_min passes spacing_mm [dither | grayscale | threshold <0-255>] [overscan <mm>]"
                .into(),
        )
    };
    let mut it = arg.split_whitespace();
    let power = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let feed = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let passes = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let spacing = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let rest: Vec<&str> = it.collect();
    let (mode, tail) = match rest.as_slice() {
        ["grayscale", tail @ ..] => (doc::Dither::Grayscale, tail),
        ["dither", tail @ ..] => (doc::Dither::FloydSteinberg, tail),
        ["threshold", level, tail @ ..] => (
            doc::Dither::Threshold(level.parse().map_err(|_| bad())?),
            tail,
        ),
        tail => (doc::Dither::Threshold(128), tail),
    };
    let overscan = match tail {
        [] => 0.0,
        ["overscan", mm] => mm.parse().map_err(|_| bad())?,
        _ => return Err(bad()),
    };
    let dither = mode;
    Ok(Operation {
        kind: OperationKind::Raster,
        power_percent: power,
        feed_mm_min: feed,
        passes,
        spacing_mm: spacing,
        dither,
        overscan_mm: overscan,
        ..Operation::default()
    })
}

fn parse_fill(arg: &str) -> Result<Operation, CommandError> {
    let bad = || {
        CommandError::BadArgument(
            "expected: power_percent feed_mm_min passes spacing_mm angle_deg [bidirectional|unidirectional]".into(),
        )
    };
    let mut it = arg.split_whitespace();
    let power = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let feed = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let passes = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let spacing = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let angle = it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)?;
    let bidirectional = match it.next() {
        None | Some("bidirectional") => true,
        Some("unidirectional") => false,
        Some(_) => return Err(bad()),
    };
    if it.next().is_some() {
        return Err(bad());
    }
    Ok(Operation {
        kind: OperationKind::Fill,
        power_percent: power,
        feed_mm_min: feed,
        passes,
        spacing_mm: spacing,
        angle_deg: angle,
        bidirectional,
        ..Operation::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_to_gcode_through_commands() {
        let mut s = Session::default();
        assert!(s
            .load_image(b"P2 2 1 255 0 255", 0.0, 0.0, f64::NAN)
            .is_err());
        assert!(s.load_image(b"P2 2 1 255 0 255", 5.0, 5.0, 4.0).is_ok());
        assert_eq!(
            s.run("op.raster", Some("40 1000 1 1 dither")),
            Ok(Output::None)
        );
        assert!(s.run("op.raster", Some("40 1000 1 1 threshold")).is_err());
        let g = s.run("gcode.export", None);
        assert!(matches!(g, Ok(Output::Text(t)) if t.contains("G0 X5 Y6.5")));
    }

    #[test]
    fn operations_can_be_edited_removed_and_reordered() {
        let mut s = Session::default();
        let _ = s.run("op.cut", Some("50 600 1"));
        let _ = s.run("op.fill", Some("30 1000 1 0.2 0"));
        // A drag sends many sets; they are one undo step.
        for v in ["51", "52", "53"] {
            assert_eq!(
                s.run("op.set", Some(&format!("0 power {v}"))),
                Ok(Output::None)
            );
        }
        assert!((s.document.operations[0].power_percent - 53.0).abs() < 1e-9);
        let _ = s.run("edit.undo", None);
        assert!((s.document.operations[0].power_percent - 50.0).abs() < 1e-9);
        assert_eq!(s.document.operations.len(), 2);
        // Invalid values and indices change nothing.
        assert!(s.run("op.set", Some("0 power 500")).is_err());
        assert!(s.run("op.set", Some("5 power 10")).is_err());
        assert!(s.run("op.set", Some("0 colour 10")).is_err());
        assert!(s.run("op.set", Some("1 direction unidirectional")).is_ok());
        assert!(!s.document.operations[1].bidirectional);
        assert!(s.run("op.move", Some("0 up")).is_err());
        assert!(s.run("op.move", Some("0 down")).is_ok());
        assert_eq!(s.document.operations[0].kind, OperationKind::Fill);
        assert!(s.run("op.remove", Some("0")).is_ok());
        assert_eq!(s.document.operations.len(), 1);
        assert!(s.run("op.remove", Some("3")).is_err());
    }

    #[test]
    fn undo_and_redo_walk_through_changes() {
        let mut s = Session::default();
        let svg = r#"<svg><rect x="5" y="5" width="10" height="10"/></svg>"#;
        assert!(s.run("edit.undo", None).is_err());
        let _ = s.run("svg.import", Some(svg));
        let _ = s.run("op.cut", Some("50 600 1"));
        assert_eq!(s.document.operations.len(), 1);
        assert_eq!(s.run("edit.undo", None), Ok(Output::None));
        assert!(s.document.operations.is_empty() && !s.document.items.is_empty());
        assert_eq!(s.run("edit.redo", None), Ok(Output::None));
        assert_eq!(s.document.operations.len(), 1);
        // A new change drops the redo branch.
        let _ = s.run("edit.undo", None);
        let _ = s.run("op.cut", Some("10 600 1"));
        assert!(!s.can_redo());
    }

    #[test]
    fn failed_commands_leave_no_trace() {
        let mut s = Session::default();
        assert!(s.run("op.cut", Some("500 600 1")).is_err());
        assert!(s.run("svg.import", Some("<nope")).is_err());
        assert!(!s.can_undo());
        assert_eq!(s.document, Document::default());
    }

    #[test]
    fn the_zero_point_is_kept_when_a_machine_profile_is_chosen() {
        let mut s = Session::default();
        assert!(s.run("machine.origin", Some("centre")).is_ok());
        let id = project::builtin_machine_ids()
            .first()
            .map(|i| (*i).to_owned());
        assert!(s.run("machine.builtin", id.as_deref()).is_ok());
        assert_eq!(s.document.machine.origin, doc::Origin::Centre);
        assert!(s.run("machine.origin", Some("nowhere")).is_err());
        assert!(s.run("edit.undo", None).is_ok());
        assert_eq!(s.document.machine.origin, doc::Origin::Centre);
    }

    #[test]
    fn the_image_moves_scales_and_turns_like_an_item() {
        let mut s = Session::default();
        assert!(s.load_image(b"P2 2 1 255 0 255", 0.0, 0.0, 10.0).is_ok());
        assert!(s.run("item.rotate", Some("1 90")).is_ok());
        let centre = s.document.images.first().map(doc::Image::centre);
        assert_eq!(centre, Some([5.0, 2.5]));
        assert!(s.run("item.size", Some("1 20 10")).is_ok());
        assert_eq!(s.document.images.first().map(|i| i.width_mm), Some(20.0));
        assert_eq!(s.document.images.first().map(doc::Image::centre), centre);
        assert!(s.run("group.move", Some("1 3 4")).is_ok());
        assert!(s.run("group.rotate", Some("1 0 0 90")).is_ok());
        assert!(s.run("item.layer", Some("1 1")).is_err());
        assert!(s.run("item.delete", Some("1")).is_ok());
        assert!(s.document.images.is_empty());
        assert!(s.run("item.move", Some("1 1 1")).is_err());
    }

    #[test]
    fn several_imports_share_one_document() {
        let mut s = Session {
            import_name: "a".to_owned(),
            ..Session::default()
        };
        let _ = s.run("svg.import", Some(SQUARE));
        s.import_name = "photo".to_owned();
        assert!(s.load_image(b"P2 1 1 255 0", 30.0, 0.0, 5.0).is_ok());
        s.import_name = "a".to_owned();
        let _ = s.run("svg.import", Some(SQUARE));
        let d = &s.document;
        assert_eq!(d.items[0].source, "a");
        assert_eq!(d.images[0].source, "photo");
        assert_eq!(d.items[1].source, "a 2");
        let mut ids: Vec<u32> = d.items.iter().map(|i| i.id).collect();
        ids.extend(d.images.iter().map(|i| i.id));
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn history_is_bounded_and_images_are_shared() {
        let mut s = Session::default();
        assert!(s.load_image(b"P2 1 1 255 0", 0.0, 0.0, 5.0).is_ok());
        for _ in 0..(HISTORY_LIMIT + 10) {
            let _ = s.run("op.cut", Some("50 600 1"));
        }
        assert_eq!(s.undo.len(), HISTORY_LIMIT);
        let first = s.undo.first().and_then(|d| d.images.first().cloned());
        assert!(first.is_some_and(|i| std::sync::Arc::strong_count(&i.bitmap) > 2));
    }

    #[test]
    fn unknown_command_is_an_error_not_a_panic() {
        assert!(Session::default().run("nope", None).is_err());
    }

    #[test]
    fn operations_get_their_own_colour_and_it_can_be_changed() {
        let mut s = Session::default();
        assert_eq!(s.run("op.cut", Some("50 600 1")), Ok(Output::None));
        assert_eq!(s.run("op.cut", Some("50 600 1")), Ok(Output::None));
        let colours: Vec<_> = s.document.operations.iter().map(|o| o.colour).collect();
        assert_eq!(colours, doc::OPERATION_COLOURS[..2].to_vec());
        assert_eq!(s.run("op.set", Some("1 colour #1F2021")), Ok(Output::None));
        assert_eq!(s.document.operations[1].colour, [0x1f, 0x20, 0x21]);
        assert!(s.run("op.set", Some("1 colour red")).is_err());
        assert_eq!(s.document.operations[1].colour, [0x1f, 0x20, 0x21]);
    }

    #[test]
    fn svg_to_gcode_through_commands() {
        let mut s = Session::default();
        let svg = r#"<svg width="20mm" height="20mm" viewBox="0 0 20 20"><rect x="5" y="5" width="10" height="10"/></svg>"#;
        assert!(
            matches!(s.run("svg.import", Some(svg)), Ok(Output::Text(t)) if t.starts_with("needs_dpi=false width_mm=10.000 height_mm=10.000"))
        );
        assert_eq!(s.run("op.cut", Some("50 600 1")), Ok(Output::None));
        let out = s.run("gcode.export", None);
        assert!(
            matches!(&out, Ok(Output::Text(g)) if g.contains("G1 X10 Y0 F600") && g.trim_end().ends_with("M2"))
        );
    }

    #[test]
    fn dpi_is_asked_for_and_changes_the_size() {
        let mut s = Session::default();
        let svg = r#"<svg><rect width="96" height="96"/></svg>"#;
        let at = |s: &Session| s.inspect_svg(svg).map(|i| (i.needs_dpi, i.width_mm));
        assert!(matches!(at(&s), Ok((true, w)) if (w - 25.4).abs() < 1e-9));
        assert_eq!(s.run("import.dpi", Some("72")), Ok(Output::None));
        assert!(matches!(at(&s), Ok((true, w)) if (w - 96.0 * 25.4 / 72.0).abs() < 1e-9));
        assert!(s.run("import.dpi", Some("0")).is_err());
        assert!(s.run("import.dpi", Some("fast")).is_err());
        assert!(s.run("import.dpi", None).is_err());
        // Inspecting changes nothing.
        assert!(!s.can_undo() && s.document.items.is_empty());
        assert!(
            matches!(s.run("svg.inspect", Some(svg)), Ok(Output::Text(t)) if t.contains("dpi=72"))
        );
    }

    #[test]
    fn fill_and_estimate_through_commands() {
        let mut s = Session::default();
        let svg = r#"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="0" y="0" width="10" height="10"/></svg>"#;
        assert!(s.run("svg.import", Some(svg)).is_ok());
        assert_eq!(s.run("op.fill", Some("40 1200 1 1 0")), Ok(Output::None));
        let est = s.run("gcode.estimate", None);
        assert!(matches!(&est, Ok(Output::Text(t)) if t.parse::<f64>().is_ok_and(|v| v > 0.0)));
        assert!(s.run("op.fill", Some("40 1200 1 0 0")).is_err());
        assert!(s.run("op.fill", Some("40 1200 1 1 0 sideways")).is_err());
    }

    #[test]
    fn machine_limits_are_checked_and_undoable() {
        let mut s = Session::default();
        assert!(s.run("machine.limits", Some("255 4000 5000")).is_ok());
        assert_eq!(s.document.machine.s_max, 255);
        assert_eq!(s.document.machine.rapid_mm_min, 5000.0);
        assert!(s.run("machine.limits", Some("0 4000 5000")).is_err());
        assert!(s.run("machine.limits", Some("255 -1 5000")).is_err());
        assert!(s.run("machine.limits", Some("255 4000")).is_err());
        assert!(s.run("edit.undo", None).is_ok());
        assert_eq!(s.document.machine.s_max, 1000);
    }

    #[test]
    fn machine_profile_and_preset_travel_between_sessions() {
        let mut a = Session::default();
        assert!(a.run("machine.dialect", Some("marlin")).is_ok());
        assert!(a.run("op.cut", Some("70 250 2")).is_ok());
        let text = |s: &mut Session, id: &str, arg: &str| match s.run(id, Some(arg)) {
            Ok(Output::Text(t)) => t,
            _ => String::new(),
        };
        let machine = text(&mut a, "machine.export", "M");
        let preset = text(&mut a, "preset.export", "P");
        let mut b = Session::default();
        assert!(b.run("machine.import", Some(&machine)).is_ok());
        assert!(b.run("preset.apply", Some(&preset)).is_ok());
        assert_eq!(b.document.machine.dialect, doc::Dialect::Marlin);
        assert_eq!(b.document.operations, a.document.operations);
        assert!(b.run("preset.apply", Some("{}")).is_err());
        assert!(b.can_undo());
    }

    #[test]
    fn machine_size_and_op_clear_are_validated_commands() {
        let mut s = Session::default();
        assert!(s.run("machine.size", Some("300 200")).is_ok());
        assert_eq!(
            (s.document.machine.width_mm, s.document.machine.height_mm),
            (300.0, 200.0)
        );
        for bad in ["0 5", "5", "a b", "1 2 3", "NaN 4", "1e9 1"] {
            assert!(s.run("machine.size", Some(bad)).is_err(), "{bad}");
        }
        assert!(s.run("op.cut", Some("10 100 1")).is_ok());
        assert!(s.run("op.clear", None).is_ok());
        assert!(s.document.operations.is_empty());
    }

    #[test]
    fn builtin_profiles_apply_and_produce_valid_gcode() {
        let mut s = Session::default();
        assert!(s.run("machine.builtin", Some("marlin-220")).is_ok());
        assert!(s.run("preset.builtin", Some("plywood-3mm-cut")).is_ok());
        assert_eq!(s.document.machine.dialect, doc::Dialect::Marlin);
        assert_eq!(s.document.operations.len(), 1);
        assert!(s.run("machine.builtin", Some("nope")).is_err());
        assert!(
            matches!(s.run("profiles.list", None), Ok(Output::Text(t)) if t.contains("wood-engrave"))
        );
    }

    #[test]
    fn bad_arguments_are_errors() {
        let mut s = Session::default();
        assert!(s.run("op.cut", Some("abc")).is_err());
        assert!(s.run("op.cut", Some("150 600 1")).is_err());
        assert!(s.run("op.cut", Some("50 600 1 9")).is_err());
        assert!(s.run("svg.import", None).is_err());
    }

    const SQUARE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm"><rect width="10" height="10"/></svg>"#;

    fn first_bounds(s: &Session) -> Option<(f64, f64, f64, f64)> {
        let (lo, hi) = s.document.items.first()?.bounds()?;
        Some((lo.x, lo.y, hi.x, hi.y))
    }

    #[test]
    fn items_are_placed_sized_rotated_and_removed() {
        let mut s = Session::default();
        assert!(s.run("svg.import", Some(SQUARE)).is_ok());
        assert!(s.run("svg.import", Some(SQUARE)).is_ok());
        assert_eq!(s.document.items.len(), 2);
        let id = s.document.items[0].id;
        assert!(s.run("item.place", Some(&format!("{id} 20 30"))).is_ok());
        assert!(s.run("item.size", Some(&format!("{id} 40 10"))).is_ok());
        let b = first_bounds(&s).unwrap_or_default();
        assert!(
            ((b.2 - b.0) - 40.0).abs() < 1e-6 && ((b.3 - b.1) - 10.0).abs() < 1e-6,
            "{b:?}"
        );
        assert!(s.run("item.layer", Some(&format!("{id} 2"))).is_ok());
        assert_eq!(s.document.items[0].layer, 2);
        assert!(s.run("item.duplicate", Some(&id.to_string())).is_ok());
        assert_eq!(s.document.items.len(), 3);
        assert!(s.run("item.delete", Some(&id.to_string())).is_ok());
        assert!(s.document.item(id).is_none());
        for bad in ["99 1 1", "x", "1", "1 NaN 2"] {
            assert!(s.run("item.move", Some(bad)).is_err(), "{bad}");
        }
        assert!(s.run("item.size", Some("2 0 5")).is_err());
        assert!(s.run("item.layer", Some("2 5000")).is_err());
    }

    #[test]
    fn dragging_an_item_is_one_undo_step() {
        let mut s = Session::default();
        let _ = s.run("svg.import", Some(SQUARE));
        let id = s.document.items[0].id;
        for _ in 0..5 {
            assert!(s.run("item.move", Some(&format!("{id} 1 0"))).is_ok());
        }
        assert!((s.document.items[0].transform.x - 5.0).abs() < 1e-9);
        assert!(s.run("edit.undo", None).is_ok());
        assert!(s.document.items[0].transform.x.abs() < 1e-9);
    }

    #[test]
    fn an_operation_only_burns_its_layer() {
        let mut s = Session::default();
        let _ = s.run("svg.import", Some(SQUARE));
        let id = s.document.items[0].id;
        let _ = s.run("item.layer", Some(&format!("{id} 1")));
        let _ = s.run("op.cut", Some("20 600 1"));
        let on_zero =
            matches!(s.run("gcode.export", None), Ok(Output::Text(t)) if t.contains("G1"));
        assert!(!on_zero);
        assert!(s.run("op.set", Some("0 layer 1")).is_ok());
        assert!(matches!(s.run("gcode.export", None), Ok(Output::Text(t)) if t.contains("G1")));
    }

    #[test]
    fn an_operation_with_items_burns_only_those() {
        let mut s = Session::default();
        let _ = s.run("svg.import", Some(SQUARE));
        let _ = s.run("op.cut", Some("20 600 1"));
        assert!(s.run("op.set", Some("0 items -")).is_ok());
        assert!(s.document.operations[0].items.is_empty());
        assert!(s.run("op.set", Some("0 name Draw")).is_ok());
        assert_eq!(s.document.operations[0].name, "Draw");
        let id = s.document.items[0].id;
        assert!(s
            .run("op.set", Some(&format!("0 items {}", id + 99)))
            .is_ok());
        let out = s.run("gcode.export", None);
        assert!(!matches!(out, Ok(Output::Text(t)) if t.contains("G1")));
        assert!(s.run("op.set", Some(&format!("0 items {id}"))).is_ok());
        assert!(matches!(s.run("gcode.export", None), Ok(Output::Text(t)) if t.contains("G1")));
    }

    #[test]
    fn colours_become_layers_and_a_second_import_goes_beside_the_first() {
        let two = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm"><rect width="10" height="10" stroke="#f00" fill="none"/><circle id="hole" cx="15" cy="5" r="4" style="stroke:#00f;fill:none"/></svg>"##;
        let mut s = Session::default();
        assert!(s.run("svg.import", Some(two)).is_ok());
        let layers: Vec<u32> = s.document.items.iter().map(|i| i.layer).collect();
        assert_eq!(layers, vec![0, 1]);
        let names: Vec<&str> = s.document.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["rect", "hole"]);
        assert_eq!(s.document.palette.len(), 2);
        assert!(s.run("svg.import", Some(SQUARE)).is_ok());
        let last = s.document.items.last().and_then(doc::Item::bounds);
        let first_right = s
            .document
            .items
            .iter()
            .take(2)
            .filter_map(doc::Item::bounds)
            .map(|(_, hi)| hi.x)
            .fold(0.0, f64::max);
        assert!(last.is_some_and(|(lo, _)| lo.x >= first_right + 9.9));
        assert_eq!(s.document.items.last().map(|i| i.layer), Some(2));
        assert!(s.run("svg.import", Some(SQUARE)).is_ok());
        assert_eq!(s.document.items.last().map(|i| i.layer), Some(2));
        assert_eq!(s.document.palette.len(), 3);
    }

    #[test]
    fn a_group_moves_scales_and_turns_together_as_one_undo_step() {
        let mut s = Session::default();
        assert!(s.run("svg.import", Some(SQUARE)).is_ok());
        assert!(s.run("svg.import", Some(SQUARE)).is_ok());
        let ids: Vec<u32> = s.document.items.iter().map(|i| i.id).collect();
        let list = format!("{},{}", ids[0], ids[1]);
        let before = s.document.items[0].bounds();
        assert!(s.run("group.move", Some(&format!("{list} 1 0"))).is_ok());
        assert!(s.run("group.move", Some(&format!("{list} 1 0"))).is_ok());
        assert!(s.run("edit.undo", None).is_ok());
        assert_eq!(s.document.items[0].bounds(), before);
        assert!(s.run("group.scale", Some(&format!("{list} 0 0 2"))).is_ok());
        assert!(s
            .run("group.rotate", Some(&format!("{list} 0 0 90")))
            .is_ok());
        assert!(s
            .run("group.scale", Some(&format!("{list} 0 0 0")))
            .is_err());
        assert!(s.run("group.move", Some("999 1 0")).is_err());
        assert!(s.run("group.delete", Some(&list)).is_ok());
        assert!(s.document.items.is_empty());
    }

    #[test]
    fn a_layer_gets_its_operation_in_one_step() {
        let mut s = Session::default();
        assert!(s.run("layer.op", Some("3 fill")).is_ok());
        assert_eq!(s.document.operations.len(), 1);
        assert_eq!(s.document.operations[0].layer, 3);
        assert_eq!(s.document.operations[0].kind, OperationKind::Fill);
        assert!(s.run("layer.op", Some("1000 cut")).is_err());
        assert!(s.run("layer.op", Some("1 raster")).is_err());
        assert_eq!(s.document.operations.len(), 1);
    }
}
