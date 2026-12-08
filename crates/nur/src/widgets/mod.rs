//! # Nur widgetlari
//!
//! Flutter'dan ilhomlangan, lekin Rust uchun yozilgan widgetlar to'plami:
//!
//! | Guruh | Widgetlar |
//! |---|---|
//! | Joylashuv | [`Column`], [`Row`], [`Wrap`], [`Center`], [`Padding`], [`SizedBox`], [`Expanded`], [`Spacer`], [`Container`], [`ConstrainedBox`] |
//! | Matn va belgi | [`Text`], [`Icon`], [`Icons`], [`Image`] |
//! | Tugmalar | [`FilledButton`], [`TonalButton`], [`OutlinedButton`], [`TextButton`], [`IconButton`], [`FloatingActionButton`] |
//! | Kiritish | [`TextField`], [`Checkbox`], [`Switch`], [`SegmentedButton`], [`DropdownButton`], [`Slider`] |
//! | Material | [`Scaffold`], [`AppBar`], [`Card`], [`ListTile`], [`Divider`], [`Chip`], [`LinearProgress`] |
//! | Dinamik | [`Show`], [`ListView`], [`ReorderableListView`] |
//! | Grafik | [`BarChart`], [`Bar`] |
//! | Fayllar | [`FilePicker`], [`nur::save_file`](crate::save_file) |
//! | Xabarlar | [`Messenger`], [`SnackBar`] |
//! | Dialoglar | [`show_dialog`], [`AlertDialog`], [`Dialog`], [`show_bottom_sheet`], [`BottomSheet`] |
//! | Navigatsiya | [`App`], [`Navigator`], [`BackButton`], [`Drawer`], [`Tabs`], [`TabBar`] |
//!
//! Bolalar Flutter'dagi `children: [...]` kabi — tuple, massiv yoki `Vec` bilan:
//!
//! ```ignore
//! Column::new().spacing(12).children((
//!     Text::new("Sarlavha").headline(),
//!     FilledButton::new("Saqlash").on_pressed(save),
//! ))
//! ```

mod app;
mod button;
mod chart;
mod dialog;
mod dynamic;
mod file;
mod icon;
mod image;
mod input;
mod layout;
mod material;
mod messenger;
mod navigator;
mod reorder;
mod select;
mod style;
mod tabs;
mod text;

pub use app::App;
pub(crate) use app::RootTheme;
pub use button::{
    FilledButton, FloatingActionButton, IconButton, OutlinedButton, TextButton, TonalButton,
};
pub use chart::{Bar, BarChart};
pub(crate) use dialog::Dialogs;
pub use dialog::{
    AlertDialog, BottomSheet, Dialog, DialogRef, Drawer, show_bottom_sheet, show_dialog,
};
pub use dynamic::{ListView, Show};
pub use file::{FilePicker, PickedFile};
pub use icon::{Icon, IconData, Icons, IntoIcon};
pub use image::{BoxFit, Image};
pub use input::{Checkbox, SegmentedButton, Switch, TextField};
pub use layout::{
    Center, Column, ConstrainedBox, Container, Expanded, Padding, Row, SizedBox, Spacer, Wrap,
};
pub use material::{AppBar, Card, Chip, Divider, LinearProgress, ListTile, Scaffold};
pub use messenger::{Messenger, SnackBar};
pub use navigator::{BackButton, Navigator, NavigatorState, RouteArgs, RouteInfo};
pub use reorder::ReorderableListView;
pub use select::{DropdownButton, Slider};
pub use style::{Color, CrossAxisAlignment, EdgeInsets, FontWeight, MainAxisAlignment, TextAlign};
pub use tabs::{TabBar, Tabs};
pub use text::Text;

use crate::view::{View, Widget};

/// Kechiktirilgan bola: ota widget chizilayotganda quriladi (Flutter'dagidek).
/// Shu tufayli ota bergan context (masalan, [`Messenger`]) bolaga ko'rinadi.
pub type Child = Box<dyn FnOnce() -> View>;

pub(crate) fn lazy<W: Widget + 'static>(widget: W) -> Child {
    Box::new(move || widget.into_view())
}

/// Bolalar: bitta widget, tuple `(a, b, c)`, massiv `[a, b]` yoki `Vec`.
pub trait Children {
    fn collect_into(self, out: &mut Vec<Child>);
}

impl<W: Widget + 'static> Children for W {
    fn collect_into(self, out: &mut Vec<Child>) {
        out.push(lazy(self));
    }
}

impl<W: Widget + 'static> Children for Vec<W> {
    fn collect_into(self, out: &mut Vec<Child>) {
        out.extend(self.into_iter().map(lazy));
    }
}

impl<W: Widget + 'static, const N: usize> Children for [W; N] {
    fn collect_into(self, out: &mut Vec<Child>) {
        out.extend(self.into_iter().map(lazy));
    }
}

macro_rules! tuple_children {
    ($($name:ident),+) => {
        impl<$($name: Widget + 'static),+> Children for ($($name,)+) {
            #[allow(non_snake_case)]
            fn collect_into(self, out: &mut Vec<Child>) {
                let ($($name,)+) = self;
                $( out.push(lazy($name)); )+
            }
        }
    };
}

tuple_children!(A);
tuple_children!(A, B);
tuple_children!(A, B, C);
tuple_children!(A, B, C, D);
tuple_children!(A, B, C, D, E);
tuple_children!(A, B, C, D, E, F);
tuple_children!(A, B, C, D, E, F, G);
tuple_children!(A, B, C, D, E, F, G, H);
tuple_children!(A, B, C, D, E, F, G, H, I);
tuple_children!(A, B, C, D, E, F, G, H, I, J);
tuple_children!(A, B, C, D, E, F, G, H, I, J, K);
tuple_children!(A, B, C, D, E, F, G, H, I, J, K, L);
