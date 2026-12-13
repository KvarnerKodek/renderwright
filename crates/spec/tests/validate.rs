use std::fs;
use std::path::Path;

use renderwright_spec::{load, read, save, validate};

fn minimal() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/application/minimal")
}

/// Loads fixtures/application/minimal with `from` replaced by `to` in `file` and returns the error text.
fn error(file: &str, from: &str, to: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    save(&read(&minimal()).unwrap(), dir.path()).unwrap();
    let path = dir.path().join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches(from).count(), 1, "`{from}` in {file}");
    fs::write(&path, text.replace(from, to)).unwrap();
    match load(dir.path()) {
        Ok(_) => panic!("{file}: `{to}` loaded without error"),
        Err(e) => e.to_string(),
    }
}

fn rejects(file: &str, from: &str, to: &str, want: &str) {
    assert_eq!(error(file, from, to), want);
}

#[test]
fn the_example_is_valid() {
    let spec = read(&minimal()).unwrap();
    assert_eq!(validate(&spec), vec![]);
}

#[test]
fn literal_colour_in_a_design_property() {
    rejects(
        "components/button.yaml",
        "color: '{color.bg}'",
        "color: '#fff'",
        "components/button.yaml:variants.primary.color: expected a {token} reference to a color token, found literal `#fff`",
    );
}

#[test]
fn unknown_property() {
    rejects(
        "components/button.yaml",
        "radius: '{radius.md}'",
        "radius: '{radius.md}'\n  min-height: 400px",
        "components/button.yaml:props.min-height: expected a known property, found `min-height`",
    );
}

#[test]
fn literal_space_in_a_design_property() {
    rejects(
        "components/card.yaml",
        "gap: '{space.4}'",
        "gap: 16",
        "components/card.yaml:props.gap: expected a {token} reference to a dimension token, found literal `16`",
    );
}

#[test]
fn literal_design_value_on_a_screen_node() {
    rejects(
        "screens/home.yaml",
        "href: /start",
        "href: /start\n      border: 1px solid",
        "screens/home.yaml:body[0].children[1].props.border: expected a {token} reference to a border token, found literal `1px solid`",
    );
}

#[test]
fn unresolved_token_reference() {
    rejects(
        "components/button.yaml",
        "radius: '{radius.md}'",
        "radius: '{radius.lg}'",
        "components/button.yaml:props.radius: expected a token defined in theme `dark`, found `{radius.lg}`\n\
         components/button.yaml:props.radius: expected a token defined in theme `light`, found `{radius.lg}`",
    );
}

#[test]
fn reference_to_a_group_is_unresolved() {
    rejects(
        "components/card.yaml",
        "background: '{color.bg}'",
        "background: '{color}'",
        "components/card.yaml:props.background: expected a token defined in theme `dark`, found `{color}`\n\
         components/card.yaml:props.background: expected a token defined in theme `light`, found `{color}`",
    );
}

#[test]
fn token_type_mismatch() {
    rejects(
        "components/button.yaml",
        "background: '{color.accent}'",
        "background: '{space.2}'",
        "components/button.yaml:variants.primary.background: expected a color token, found `{space.2}`, a dimension token in theme `dark`\n\
         components/button.yaml:variants.primary.background: expected a color token, found `{space.2}`, a dimension token in theme `light`",
    );
}

#[test]
fn unknown_component() {
    rejects(
        "screens/home.yaml",
        "component: card",
        "component: panel",
        "screens/home.yaml:body[0].component: expected a component listed in spec.yaml or a primitive, found `panel`",
    );
}

#[test]
fn unknown_primitive() {
    rejects(
        "components/card.yaml",
        "primitive: stack",
        "primitive: carousel",
        "components/card.yaml:primitive: expected a primitive (stack, grid, text, heading, button, link, input, card, media, nav, badge, table, row, cell, tabs, tab, code, icon, select, checkbox, switch, textarea, modal, progress), found `carousel`",
    );
}

#[test]
fn unknown_variant() {
    rejects(
        "screens/home.yaml",
        "variant: primary",
        "variant: tertiary",
        "screens/home.yaml:body[0].children[1].variant: expected a variant of `button`: `primary`, `secondary`, found `tertiary`",
    );
}

#[test]
fn unknown_state() {
    rejects(
        "screens/home.yaml",
        "variant: primary",
        "variant: primary\n    state: hover",
        "screens/home.yaml:body[0].children[1].state: expected a state of `button`: `default`, `disabled`, found `hover`",
    );
}

#[test]
fn variant_on_a_component_without_variants() {
    rejects(
        "screens/home.yaml",
        "component: card",
        "component: card\n  variant: raised",
        "screens/home.yaml:body[0].variant: expected no variant (component `card` defines none), found `raised`",
    );
}

#[test]
fn variant_on_a_primitive() {
    rejects(
        "screens/home.yaml",
        "component: heading",
        "component: heading\n    variant: large",
        "screens/home.yaml:body[0].children[0].variant: expected no variant on primitive `heading`, found `large`",
    );
}

#[test]
fn duplicate_node_id() {
    rejects(
        "screens/home.yaml",
        "id: cta",
        "id: hero",
        "screens/home.yaml:body[0].children[1].id: expected an id unique within the screen, found `hero`, also at body[0].id",
    );
}

#[test]
fn unknown_field() {
    rejects(
        "screens/home.yaml",
        "variant: primary",
        "variant: primary\n    colour: red",
        "screens/home.yaml:body[0].children[1].colour: expected one of `id`, `component`, `variant`, `state`, `text`, `select`, `props`, `at`, `children`, found field `colour`",
    );
}

#[test]
fn missing_field() {
    rejects(
        "screens/home.yaml",
        "title: Home\n",
        "",
        "screens/home.yaml:1:1: expected field `title`, found none",
    );
}

#[test]
fn wrong_scalar_type() {
    rejects(
        "spec.yaml",
        "width: 1280",
        "width: wide",
        "spec.yaml:breakpoints.desktop.width: expected u32, found string \"wide\"",
    );
}

#[test]
fn prop_that_is_not_a_scalar() {
    rejects(
        "screens/home.yaml",
        "href: /start",
        "href: [/start]",
        "screens/home.yaml:body[0].children[1].props.href: expected a boolean, number or string, found sequence",
    );
}

#[test]
fn yaml_syntax_error() {
    rejects(
        "components/card.yaml",
        "primitive: stack",
        "primitive: \"stack",
        "components/card.yaml:primitive: found unexpected end of stream at line 8 column 1, while scanning a quoted scalar",
    );
}

#[test]
fn json_syntax_error() {
    rejects(
        "tokens/dark.tokens.json",
        "\"color\": {",
        "\"color\" {",
        "tokens/dark.tokens.json:2:11: expected `:`",
    );
}

#[test]
fn unknown_token_type() {
    rejects(
        "tokens/dark.tokens.json",
        "\"$type\": \"color\"",
        "\"$type\": \"colour\"",
        "tokens/dark.tokens.json:color.$type: expected a DTCG token type, found string `colour`",
    );
}

#[test]
fn unknown_token_key() {
    rejects(
        "tokens/light.tokens.json",
        "\"$description\": \"Interactive elements\"",
        "\"$comment\": \"Interactive elements\"",
        "tokens/light.tokens.json:color.accent.$comment: expected $type, $value, $description, $deprecated or $extensions in a token, found `$comment`",
    );
}

#[test]
fn token_value_of_the_wrong_shape() {
    rejects(
        "tokens/light.tokens.json",
        "\"$value\": \"#111113\"",
        "\"$value\": \"black\"",
        "tokens/light.tokens.json:color.ink.$value: expected a hex colour such as `#34e7b8`, found string `black`",
    );
}

#[test]
fn dimension_with_an_unknown_unit() {
    rejects(
        "tokens/light.tokens.json",
        "\"value\": 6,\n        \"unit\": \"px\"",
        "\"value\": 6,\n        \"unit\": \"pt\"",
        "tokens/light.tokens.json:radius.md.$value: expected {\"value\": <number>, \"unit\": px|rem}, found an object",
    );
}

#[test]
fn composite_token_missing_a_field() {
    rejects(
        "tokens/light.tokens.json",
        ",\n        \"lineHeight\": 1.5",
        "",
        "tokens/light.tokens.json:type.body.$value: expected field `lineHeight`, found none",
    );
}

#[test]
fn composite_field_aliasing_the_wrong_type() {
    rejects(
        "tokens/light.tokens.json",
        "\"fontWeight\": 400",
        "\"fontWeight\": \"{color.ink}\"",
        "tokens/light.tokens.json:type.body.$value.fontWeight: expected a fontWeight token, found `{color.ink}`, a color token",
    );
}

#[test]
fn untyped_token() {
    rejects(
        "tokens/light.tokens.json",
        "\"$type\": \"dimension\",\n      \"$value\": {\n        \"value\": 6",
        "\"$value\": {\n        \"value\": 6",
        "tokens/light.tokens.json:radius.md.$type: expected a $type on the token or an enclosing group, found none",
    );
}

#[test]
fn alias_to_a_missing_token() {
    rejects(
        "tokens/light.tokens.json",
        "\"$value\": \"#111113\"",
        "\"$value\": \"{color.text}\"",
        "tokens/light.tokens.json:color.ink.$value: expected a token defined in theme `light`, found `{color.text}`",
    );
}

#[test]
fn alias_cycle() {
    let err = error(
        "tokens/light.tokens.json",
        "\"surface\": {\n      \"$value\": \"#ffffff\"",
        "\"surface\": {\n      \"$value\": \"{color.surface}\"",
    );
    assert_eq!(
        err,
        "tokens/light.tokens.json:color.surface.$value: expected an alias chain that ends in a value, found a cycle through `{color.surface}`"
    );
}

#[test]
fn unsafe_manifest_name() {
    rejects(
        "spec.yaml",
        "- card\n",
        "- ../card\n",
        "spec.yaml:components[1]: expected a unique name of [a-z0-9_-] starting with a letter or digit, found `../card`",
    );
}

#[test]
fn literal_opacity() {
    rejects(
        "components/button.yaml",
        "opacity: '{opacity.disabled}'",
        "opacity: 0.5",
        "components/button.yaml:states.disabled.opacity: expected a {token} reference to a number token, found literal `0.5`",
    );
}

#[test]
fn unknown_layout_keyword() {
    rejects(
        "components/card.yaml",
        "gap: '{space.4}'",
        "gap: '{space.4}'\n  direction: diagonal",
        "components/card.yaml:props.direction: expected one of `row`, `column`, found literal `diagonal`",
    );
}

#[test]
fn count_out_of_range() {
    rejects(
        "screens/home.yaml",
        "level: 1",
        "level: 7",
        "screens/home.yaml:body[0].children[0].props.level: expected a whole number from 1 to 6, found literal `7`",
    );
}

#[test]
fn progress_value_out_of_range() {
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: progress\n    props:\n      value: 101\n"),
        "screens/home.yaml:body[0].children[2].props.value: expected a whole number from 0 to 100, found literal `101`",
    );
}

#[test]
fn literal_border_left_colour() {
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: card\n    props:\n      borderLeft: '#fff'\n"),
        "screens/home.yaml:body[0].children[2].props.borderLeft: expected a {token} reference to a color token, found literal `#fff`",
    );
}

#[test]
fn children_on_a_void_primitive() {
    rejects(
        "screens/home.yaml",
        "      href: /start\n",
        "      href: /start\n  - component: input\n    children:\n    - component: text\n",
        "screens/home.yaml:body[0].children[2].children: expected no children on primitive `input`, found 1 child",
    );
}

#[test]
fn a_page_that_is_no_component() {
    rejects(
        "spec.yaml",
        "components:\n",
        "page: surface\ncomponents:\n",
        "spec.yaml:page: expected a component of the spec: `button`, `card`, found `surface`",
    );
}

#[test]
fn media_may_hold_children_laid_over_it() {
    let (from, to) = (
        "      href: /start\n",
        "      href: /start\n  - component: media\n    children:\n    - component: text\n",
    );
    let dir = tempfile::tempdir().unwrap();
    save(&read(&minimal()).unwrap(), dir.path()).unwrap();
    let path = dir.path().join("screens/home.yaml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replacen(from, to, 1)).unwrap();
    assert_eq!(validate(&read(dir.path()).unwrap()), vec![]);
}

/// fixtures/application/minimal with the hero card's children moved into the card component, plus `edits`.
fn with_card_body(edits: &[(&str, &str, &str)]) -> Result<renderwright_spec::Spec, String> {
    let dir = tempfile::tempdir().unwrap();
    save(&read(&minimal()).unwrap(), dir.path()).unwrap();
    let home = dir.path().join("screens/home.yaml");
    let text = fs::read_to_string(&home).unwrap();
    let (head, children) = text.split_once("  children:\n").unwrap();
    fs::write(&home, head).unwrap();
    let card = dir.path().join("components/card.yaml");
    let body = children
        .lines()
        .map(|l| &l[2..])
        .collect::<Vec<_>>()
        .join("\n");
    let card_text = fs::read_to_string(&card).unwrap();
    fs::write(&card, format!("{card_text}children:\n{body}\n")).unwrap();
    for (file, from, to) in edits {
        let path = dir.path().join(file);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches(from).count(), 1, "`{from}` in {file}");
        fs::write(&path, text.replace(from, to)).unwrap();
    }
    load(dir.path()).map_err(|e| e.to_string())
}

#[test]
fn a_component_body_is_validated_and_rendered_where_the_node_has_no_children() {
    let spec = with_card_body(&[]).unwrap();
    let hero = &spec.screens["home"].body[0];
    assert!(hero.children.is_empty());
    assert_eq!(spec.children(hero).len(), 2);
    assert_eq!(
        with_card_body(&[(
            "components/card.yaml",
            "variant: primary",
            "variant: tertiary"
        )])
        .unwrap_err(),
        "components/card.yaml:children[1].variant: expected a variant of `button`: `primary`, `secondary`, found `tertiary`"
    );
}

#[test]
fn an_id_a_body_brings_in_must_be_unique_within_the_screen() {
    assert_eq!(
        with_card_body(&[("components/card.yaml", "- id: cta", "- id: hero")]).unwrap_err(),
        "screens/home.yaml:body[0](card).children[1].id: expected an id unique within the screen, found `hero`, also at body[0].id"
    );
}

#[test]
fn a_component_that_holds_itself() {
    rejects(
        "components/card.yaml",
        "radius: '{radius.md}'\n",
        "radius: '{radius.md}'\nchildren:\n- component: card\n",
        "components/card.yaml:children: expected no component that holds itself, found card -> card",
    );
}

#[test]
fn breakpoint_override_names_an_unknown_breakpoint() {
    rejects(
        "screens/home.yaml",
        "- id: hero\n",
        "- id: hero\n  at:\n    watch:\n      columns: 1\n",
        "screens/home.yaml:body[0].at.watch: expected a breakpoint of spec.yaml: `desktop`, `mobile`, found `watch`",
    );
}

#[test]
fn breakpoint_override_props_are_validated_like_props() {
    rejects(
        "components/card.yaml",
        "radius: '{radius.md}'",
        "radius: '{radius.md}'\nat:\n  mobile:\n    gap: 16",
        "components/card.yaml:at.mobile.gap: expected a {token} reference to a dimension token, found literal `16`",
    );
}

#[test]
fn breakpoints_have_distinct_widths() {
    rejects(
        "spec.yaml",
        "width: 390",
        "width: 1280",
        "spec.yaml:breakpoints.mobile.width: expected a width no other breakpoint has, found `1280`, also at breakpoints.desktop.width",
    );
}

#[test]
fn width_and_hidden_props() {
    rejects(
        "components/card.yaml",
        "gap: '{space.4}'",
        "gap: '{space.4}'\n  width: 50%",
        "components/card.yaml:props.width: expected `auto`, `full` or a {token} reference to a dimension token, found literal `50%`",
    );
    rejects(
        "components/card.yaml",
        "gap: '{space.4}'",
        "gap: '{space.4}'\n  hidden: yes",
        "components/card.yaml:props.hidden: expected `true`, found literal `yes`",
    );
    rejects(
        "components/card.yaml",
        "gap: '{space.4}'",
        "gap: '{space.4}'\n  hidden: false",
        "components/card.yaml:props.hidden: expected `true`, found literal `false`",
    );
}

const CTA: &str = "      href: /start\n";

/// fixtures/application/minimal with `table` appended to the hero card.
fn with_table(table: &str) -> String {
    format!("{CTA}  - component: table\n    children:\n{table}")
}

#[test]
fn tables_nest_rows_in_tables_and_cells_in_rows() {
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: row\n"),
        "screens/home.yaml:body[0].children[2].component: expected a `row` only inside a `table`, found one inside a `stack`",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &with_table("    - component: cell\n      props:\n        header: true\n"),
        "screens/home.yaml:body[0].children[2].children[0].component: expected a `row` inside a `table`, found `cell`",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: tabs\n    children:\n    - component: text\n"),
        "screens/home.yaml:body[0].children[2].children[0].component: expected a `tab` inside a `tabs`, found `text`",
    );
}

#[test]
fn a_table_has_header_rows_first() {
    let row = |header: bool| {
        let props = if header {
            "      props:\n        header: true\n"
        } else {
            ""
        };
        format!(
            "    - component: row\n{props}      children:\n      - component: cell\n        text: A\n"
        )
    };
    rejects(
        "screens/home.yaml",
        CTA,
        &with_table(&row(false)),
        "screens/home.yaml:body[0].children[2].children: expected a header row or header cell, found none",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &with_table(&(row(false) + &row(true))),
        "screens/home.yaml:body[0].children[2].children[1].props.header: expected header rows before every other row, found a header row after a body row",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &with_table(&row(true).replace("true", "yes")),
        "screens/home.yaml:body[0].children[2].children: expected a header row or header cell, found none\n\
         screens/home.yaml:body[0].children[2].children[0].props.header: expected `true` or `false`, found literal `yes`",
    );
}

#[test]
fn an_icon_names_a_vendored_tabler_icon() {
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: icon\n    props:\n      icon: unicorn\n"),
        "screens/home.yaml:body[0].children[2].props.icon: expected a vendored Tabler icon such as `arrow-right`, found literal `unicorn`",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: icon\n"),
        "screens/home.yaml:body[0].children[2].props.icon: expected an `icon` prop naming a Tabler icon, found none",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: code\n    children:\n    - component: text\n"),
        "screens/home.yaml:body[0].children[2].children: expected no children on primitive `code`, found 1 child",
    );
}

#[test]
fn form_controls_take_flags_and_no_children() {
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: text\n    props:\n      checked: true\n"),
        "screens/home.yaml:body[0].children[2].props.checked: expected `checked` only on `checkbox` or `switch`, found one on `text`",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: card\n    props:\n      disabled: true\n"),
        "screens/home.yaml:body[0].children[2].props.disabled: expected `disabled` only on `button`, `input`, `select`, `textarea`, `checkbox` or `switch`, found one on `stack`",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: switch\n    props:\n      disabled: yes\n"),
        "screens/home.yaml:body[0].children[2].props.disabled: expected `true` or `false`, found literal `yes`",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: button\n    props:\n      error: true\n"),
        "screens/home.yaml:body[0].children[2].props.error: expected `error` only on `input`, `select`, `textarea`, `checkbox` or `switch`, found one on `button`",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: modal\n    children:\n    - component: text\n"),
        "screens/home.yaml:body[0].children[2].props.background: expected a `background` prop, so the modal is opaque over its scrim, found none",
    );
    rejects(
        "screens/home.yaml",
        CTA,
        &format!("{CTA}  - component: select\n    children:\n    - component: text\n"),
        "screens/home.yaml:body[0].children[2].children: expected no children on primitive `select`, found 1 child",
    );
}
