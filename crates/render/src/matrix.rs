use std::fmt;

use renderwright_spec::Spec;

/// What a render shows: one component in one variant and state, or a whole screen.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    Component {
        name: String,
        variant: Option<String>,
        state: Option<String>,
    },
    Screen(String),
}

/// One render: a target at a breakpoint in a theme.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Cell {
    pub target: Target,
    pub breakpoint: String,
    pub theme: String,
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.target {
            Target::Component {
                name,
                variant,
                state,
            } => write!(
                f,
                "components/{name}/{}/{}",
                variant.as_deref().unwrap_or("-"),
                state.as_deref().unwrap_or("-")
            )?,
            Target::Screen(name) => write!(f, "screens/{name}")?,
        }
        write!(f, "/{}/{}", self.breakpoint, self.theme)
    }
}

/// Every component × variant × state and every screen, each at every breakpoint in every theme.
pub fn matrix(spec: &Spec) -> Vec<Cell> {
    fn names<V>(map: &indexmap::IndexMap<String, V>) -> Vec<Option<String>> {
        if map.is_empty() {
            vec![None]
        } else {
            map.keys().cloned().map(Some).collect()
        }
    }
    let mut targets = Vec::new();
    for (name, component) in &spec.components {
        for variant in names(&component.variants) {
            for state in names(&component.states) {
                targets.push(Target::Component {
                    name: name.clone(),
                    variant: variant.clone(),
                    state,
                });
            }
        }
    }
    targets.extend(spec.screens.keys().cloned().map(Target::Screen));
    let mut cells = Vec::new();
    for target in targets {
        for breakpoint in spec.breakpoints.keys() {
            for theme in spec.themes.keys() {
                cells.push(Cell {
                    target: target.clone(),
                    breakpoint: breakpoint.clone(),
                    theme: theme.clone(),
                });
            }
        }
    }
    cells
}
