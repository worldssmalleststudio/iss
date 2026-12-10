//! Official Tailwind CSS v4 typed color palette constants (`palette::ZINC_900`, etc.).
//!
//! Derived from Tailwind CSS v4 `theme.css` OKLCH definitions via CSS Color 4
//! OKLCH -> OKLab -> linear sRGB -> gamut-mapped sRGB conversion.

use crate::color::IssColor;

pub const TRANSPARENT: IssColor = IssColor::TRANSPARENT;
pub const BLACK: IssColor = IssColor::BLACK;
pub const WHITE: IssColor = IssColor::WHITE;

macro_rules! define_palette_family {
    (
        $arr_name:ident,
        $c50:ident = $v50:expr,
        $c100:ident = $v100:expr,
        $c200:ident = $v200:expr,
        $c300:ident = $v300:expr,
        $c400:ident = $v400:expr,
        $c500:ident = $v500:expr,
        $c600:ident = $v600:expr,
        $c700:ident = $v700:expr,
        $c800:ident = $v800:expr,
        $c900:ident = $v900:expr,
        $c950:ident = $v950:expr $(,)?
    ) => {
        pub const $c50: IssColor = IssColor::from_hex_u32($v50);
        pub const $c100: IssColor = IssColor::from_hex_u32($v100);
        pub const $c200: IssColor = IssColor::from_hex_u32($v200);
        pub const $c300: IssColor = IssColor::from_hex_u32($v300);
        pub const $c400: IssColor = IssColor::from_hex_u32($v400);
        pub const $c500: IssColor = IssColor::from_hex_u32($v500);
        pub const $c600: IssColor = IssColor::from_hex_u32($v600);
        pub const $c700: IssColor = IssColor::from_hex_u32($v700);
        pub const $c800: IssColor = IssColor::from_hex_u32($v800);
        pub const $c900: IssColor = IssColor::from_hex_u32($v900);
        pub const $c950: IssColor = IssColor::from_hex_u32($v950);

        pub(crate) const $arr_name: [IssColor; 11] = [
            $c50, $c100, $c200, $c300, $c400, $c500, $c600, $c700, $c800, $c900, $c950,
        ];
    };
}

define_palette_family!(
    SLATE_SCALE,
    SLATE_50 = 0xf8fafc,
    SLATE_100 = 0xf1f5f9,
    SLATE_200 = 0xe2e8f0,
    SLATE_300 = 0xcad5e2,
    SLATE_400 = 0x90a1b9,
    SLATE_500 = 0x62748e,
    SLATE_600 = 0x45556c,
    SLATE_700 = 0x314158,
    SLATE_800 = 0x1d293d,
    SLATE_900 = 0x0f172b,
    SLATE_950 = 0x020618,
);

define_palette_family!(
    GRAY_SCALE,
    GRAY_50 = 0xf9fafb,
    GRAY_100 = 0xf3f4f6,
    GRAY_200 = 0xe5e7eb,
    GRAY_300 = 0xd1d5dc,
    GRAY_400 = 0x99a1af,
    GRAY_500 = 0x6a7282,
    GRAY_600 = 0x4a5565,
    GRAY_700 = 0x364153,
    GRAY_800 = 0x1e2939,
    GRAY_900 = 0x101828,
    GRAY_950 = 0x030712,
);

define_palette_family!(
    ZINC_SCALE,
    ZINC_50 = 0xfafafa,
    ZINC_100 = 0xf4f4f5,
    ZINC_200 = 0xe4e4e7,
    ZINC_300 = 0xd4d4d8,
    ZINC_400 = 0x9f9fa9,
    ZINC_500 = 0x71717b,
    ZINC_600 = 0x52525c,
    ZINC_700 = 0x3f3f46,
    ZINC_800 = 0x27272a,
    ZINC_900 = 0x18181b,
    ZINC_950 = 0x09090b,
);

define_palette_family!(
    NEUTRAL_SCALE,
    NEUTRAL_50 = 0xfafafa,
    NEUTRAL_100 = 0xf5f5f5,
    NEUTRAL_200 = 0xe5e5e5,
    NEUTRAL_300 = 0xd4d4d4,
    NEUTRAL_400 = 0xa1a1a1,
    NEUTRAL_500 = 0x737373,
    NEUTRAL_600 = 0x525252,
    NEUTRAL_700 = 0x404040,
    NEUTRAL_800 = 0x262626,
    NEUTRAL_900 = 0x171717,
    NEUTRAL_950 = 0x0a0a0a,
);

define_palette_family!(
    STONE_SCALE,
    STONE_50 = 0xfafaf9,
    STONE_100 = 0xf5f5f4,
    STONE_200 = 0xe7e5e4,
    STONE_300 = 0xd6d3d1,
    STONE_400 = 0xa6a09b,
    STONE_500 = 0x79716b,
    STONE_600 = 0x57534d,
    STONE_700 = 0x44403b,
    STONE_800 = 0x292524,
    STONE_900 = 0x1c1917,
    STONE_950 = 0x0c0a09,
);

define_palette_family!(
    RED_SCALE,
    RED_50 = 0xfef2f2,
    RED_100 = 0xffe2e2,
    RED_200 = 0xffc9c9,
    RED_300 = 0xffa2a2,
    RED_400 = 0xff6467,
    RED_500 = 0xfb2c36,
    RED_600 = 0xe7000b,
    RED_700 = 0xc10007,
    RED_800 = 0x9f0712,
    RED_900 = 0x82181a,
    RED_950 = 0x460809,
);

define_palette_family!(
    ORANGE_SCALE,
    ORANGE_50 = 0xfff7ed,
    ORANGE_100 = 0xffedd4,
    ORANGE_200 = 0xffd6a8,
    ORANGE_300 = 0xffb86a,
    ORANGE_400 = 0xff8904,
    ORANGE_500 = 0xff6900,
    ORANGE_600 = 0xf54a00,
    ORANGE_700 = 0xca3500,
    ORANGE_800 = 0x9f2d00,
    ORANGE_900 = 0x7e2a0c,
    ORANGE_950 = 0x441306,
);

define_palette_family!(
    AMBER_SCALE,
    AMBER_50 = 0xfffbeb,
    AMBER_100 = 0xfef3c6,
    AMBER_200 = 0xfee685,
    AMBER_300 = 0xffd230,
    AMBER_400 = 0xffba00,
    AMBER_500 = 0xfd9a00,
    AMBER_600 = 0xe17100,
    AMBER_700 = 0xbb4d00,
    AMBER_800 = 0x973c00,
    AMBER_900 = 0x7b3306,
    AMBER_950 = 0x461901,
);

define_palette_family!(
    YELLOW_SCALE,
    YELLOW_50 = 0xfefce8,
    YELLOW_100 = 0xfef9c2,
    YELLOW_200 = 0xfff085,
    YELLOW_300 = 0xffdf20,
    YELLOW_400 = 0xfcc800,
    YELLOW_500 = 0xefb100,
    YELLOW_600 = 0xd08700,
    YELLOW_700 = 0xa65f00,
    YELLOW_800 = 0x894b00,
    YELLOW_900 = 0x733e0a,
    YELLOW_950 = 0x432004,
);

define_palette_family!(
    LIME_SCALE,
    LIME_50 = 0xf7fee7,
    LIME_100 = 0xecfcca,
    LIME_200 = 0xd8f999,
    LIME_300 = 0xbbf451,
    LIME_400 = 0x9ae600,
    LIME_500 = 0x7ccf00,
    LIME_600 = 0x5ea500,
    LIME_700 = 0x497d00,
    LIME_800 = 0x3d6300,
    LIME_900 = 0x35530e,
    LIME_950 = 0x192e03,
);

define_palette_family!(
    GREEN_SCALE,
    GREEN_50 = 0xf0fdf4,
    GREEN_100 = 0xdcfce7,
    GREEN_200 = 0xb9f8cf,
    GREEN_300 = 0x7bf1a8,
    GREEN_400 = 0x05df72,
    GREEN_500 = 0x00c951,
    GREEN_600 = 0x00a63e,
    GREEN_700 = 0x008236,
    GREEN_800 = 0x016630,
    GREEN_900 = 0x0d542b,
    GREEN_950 = 0x032e15,
);

define_palette_family!(
    EMERALD_SCALE,
    EMERALD_50 = 0xecfdf5,
    EMERALD_100 = 0xd0fae5,
    EMERALD_200 = 0xa4f4cf,
    EMERALD_300 = 0x5ee9b5,
    EMERALD_400 = 0x00d492,
    EMERALD_500 = 0x00bc7d,
    EMERALD_600 = 0x009966,
    EMERALD_700 = 0x007a55,
    EMERALD_800 = 0x006045,
    EMERALD_900 = 0x004f3b,
    EMERALD_950 = 0x002c22,
);

define_palette_family!(
    TEAL_SCALE,
    TEAL_50 = 0xf0fdfa,
    TEAL_100 = 0xcbfbf1,
    TEAL_200 = 0x96f7e4,
    TEAL_300 = 0x46ecd5,
    TEAL_400 = 0x00d5be,
    TEAL_500 = 0x00bba7,
    TEAL_600 = 0x009689,
    TEAL_700 = 0x00786f,
    TEAL_800 = 0x005f5a,
    TEAL_900 = 0x0b4f4a,
    TEAL_950 = 0x022f2e,
);

define_palette_family!(
    CYAN_SCALE,
    CYAN_50 = 0xecfeff,
    CYAN_100 = 0xcefafe,
    CYAN_200 = 0xa2f4fd,
    CYAN_300 = 0x53eafd,
    CYAN_400 = 0x00d3f2,
    CYAN_500 = 0x00b8db,
    CYAN_600 = 0x0092b8,
    CYAN_700 = 0x007595,
    CYAN_800 = 0x005f78,
    CYAN_900 = 0x104e64,
    CYAN_950 = 0x053345,
);

define_palette_family!(
    SKY_SCALE,
    SKY_50 = 0xf0f9ff,
    SKY_100 = 0xdff2fe,
    SKY_200 = 0xb8e6fe,
    SKY_300 = 0x74d4ff,
    SKY_400 = 0x00bcff,
    SKY_500 = 0x00a6f4,
    SKY_600 = 0x0084d1,
    SKY_700 = 0x0069a8,
    SKY_800 = 0x00598a,
    SKY_900 = 0x024a70,
    SKY_950 = 0x052f4a,
);

define_palette_family!(
    BLUE_SCALE,
    BLUE_50 = 0xeff6ff,
    BLUE_100 = 0xdbeafe,
    BLUE_200 = 0xbedbff,
    BLUE_300 = 0x8ec5ff,
    BLUE_400 = 0x51a2ff,
    BLUE_500 = 0x2b7fff,
    BLUE_600 = 0x155dfc,
    BLUE_700 = 0x1447e6,
    BLUE_800 = 0x193cb8,
    BLUE_900 = 0x1c398e,
    BLUE_950 = 0x162456,
);

define_palette_family!(
    INDIGO_SCALE,
    INDIGO_50 = 0xeef2ff,
    INDIGO_100 = 0xe0e7ff,
    INDIGO_200 = 0xc6d2ff,
    INDIGO_300 = 0xa3b3ff,
    INDIGO_400 = 0x7c86ff,
    INDIGO_500 = 0x615fff,
    INDIGO_600 = 0x4f39f6,
    INDIGO_700 = 0x432dd7,
    INDIGO_800 = 0x372aac,
    INDIGO_900 = 0x312c85,
    INDIGO_950 = 0x1e1a4d,
);

define_palette_family!(
    VIOLET_SCALE,
    VIOLET_50 = 0xf5f3ff,
    VIOLET_100 = 0xede9fe,
    VIOLET_200 = 0xddd6ff,
    VIOLET_300 = 0xc4b4ff,
    VIOLET_400 = 0xa684ff,
    VIOLET_500 = 0x8e51ff,
    VIOLET_600 = 0x7f22fe,
    VIOLET_700 = 0x7008e7,
    VIOLET_800 = 0x5d0ec0,
    VIOLET_900 = 0x4d179a,
    VIOLET_950 = 0x2f0d68,
);

define_palette_family!(
    PURPLE_SCALE,
    PURPLE_50 = 0xfaf5ff,
    PURPLE_100 = 0xf3e8ff,
    PURPLE_200 = 0xe9d4ff,
    PURPLE_300 = 0xdab2ff,
    PURPLE_400 = 0xc27aff,
    PURPLE_500 = 0xad46ff,
    PURPLE_600 = 0x9810fa,
    PURPLE_700 = 0x8200db,
    PURPLE_800 = 0x6e11b0,
    PURPLE_900 = 0x59168b,
    PURPLE_950 = 0x3c0366,
);

define_palette_family!(
    FUCHSIA_SCALE,
    FUCHSIA_50 = 0xfdf4ff,
    FUCHSIA_100 = 0xfae8ff,
    FUCHSIA_200 = 0xf6cfff,
    FUCHSIA_300 = 0xf4a8ff,
    FUCHSIA_400 = 0xed6bff,
    FUCHSIA_500 = 0xe12afb,
    FUCHSIA_600 = 0xc800de,
    FUCHSIA_700 = 0xa800b7,
    FUCHSIA_800 = 0x8a0194,
    FUCHSIA_900 = 0x721378,
    FUCHSIA_950 = 0x4b004f,
);

define_palette_family!(
    PINK_SCALE,
    PINK_50 = 0xfdf2f8,
    PINK_100 = 0xfce7f3,
    PINK_200 = 0xfccee8,
    PINK_300 = 0xfda5d5,
    PINK_400 = 0xfb64b6,
    PINK_500 = 0xf6339a,
    PINK_600 = 0xe60076,
    PINK_700 = 0xc6005c,
    PINK_800 = 0xa3004c,
    PINK_900 = 0x861043,
    PINK_950 = 0x510424,
);

define_palette_family!(
    ROSE_SCALE,
    ROSE_50 = 0xfff1f2,
    ROSE_100 = 0xffe4e6,
    ROSE_200 = 0xffccd3,
    ROSE_300 = 0xffa1ad,
    ROSE_400 = 0xff637e,
    ROSE_500 = 0xff2056,
    ROSE_600 = 0xec003f,
    ROSE_700 = 0xc70036,
    ROSE_800 = 0xa50036,
    ROSE_900 = 0x8b0836,
    ROSE_950 = 0x4d0218,
);
