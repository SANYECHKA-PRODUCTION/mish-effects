# Effects

What every effect does and the values it takes. The list is made from the descriptions in
`crates/mish-effects`: `MISH_UPDATE_DOCS=1 cargo test -p mish-app --bin mish effect_docs`.

Values outside the range count as its nearest end. All parameters can be animated.

<!-- effects:begin -->

## Blur & Sharpen

### Box Blur (Размытие по квадрату)

In projects: `box_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 2000 px | 20 px |
| Iterations | `iterations` | 1 to 10 | 1 |
| Directions | `directions` | Both, Horizontal, Vertical | Both |
| Keep Outline | `keep_shape` | on, off | off |

### Channel Blur (Размытие по каналам)

In projects: `channel_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Red Radius | `red` | 0 to 2000 px | 0 px |
| Green Radius | `green` | 0 to 2000 px | 0 px |
| Blue Radius | `blue` | 0 to 2000 px | 0 px |
| Opacity Radius | `alpha` | 0 to 2000 px | 0 px |
| Directions | `directions` | Both, Horizontal, Vertical | Both |

### Directional Blur (Направленное размытие)

In projects: `directional_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Direction | `direction` | any angle | 90° |
| Length | `length` | 0 to 2000 px | 40 px |

### Gaussian Blur (Размытие по Гауссу)

In projects: `gaussian_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 2000 px | 20 px |
| Directions | `directions` | Both, Horizontal, Vertical | Both |
| Keep Outline | `keep_shape` | on, off | off |

### Lens Blur (Размытие объектива)

In projects: `lens_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 500 px | 20 px |
| Iris Shape | `shape` | Circle, 3 Blades, 4 Blades, 5 Blades, 6 Blades, 7 Blades, 8 Blades | Circle |
| Rotation | `rotation` | any angle | 0° |
| Roundness | `roundness` | 0 to 100 % | 0 % |
| Highlight Gain | `highlights` | 0 to 2000 % | 0 % |
| Highlight Threshold | `threshold` | 0 to 100 % | 85 % |
| Depth Map | `map` | a layer of the composition | none |
| Map Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Depth in Focus | `focus` | 0 to 100 % | 0 % |

### Blur by Map (Размытие по карте)

In projects: `map_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 2000 px | 40 px |
| Map Layer | `map` | a layer of the composition | none |
| Map Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Dark Is Blurred | `invert` | on, off | off |

### Sharpen (Резкость)

In projects: `sharpen`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Amount | `amount` | 0 to 1000 % | 100 % |
| Radius | `radius` | 0 to 500 px | 3 px |
| Threshold | `threshold` | 0 to 100 % | 0 % |

### Spin Blur (Круговое размытие)

In projects: `spin_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Angle | `angle` | 0 to 359° | 15° |

### Edge-Preserving Blur (Размытие с сохранением краёв)

In projects: `surface_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 500 px | 10 px |
| Threshold | `threshold` | 0 to 100 % | 15 % |
| View | `view` | Picture, Edges, Edges over the Picture | Picture |

### Zoom Blur (Размытие от центра)

In projects: `zoom_blur`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Amount | `amount` | 0 to 200 % | 20 % |

## Channels

### Channels as Hue or Brightness (Каналы в тон и яркость)

In projects: `channel_space`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Channels Become | `space` | Hue, Saturation, Lightness, Hue, Saturation, Value, YUV | Hue, Saturation, Lightness |
| Back to Red, Green, Blue | `back` | on, off | off |

### Swap Channels (Перестановка каналов)

In projects: `channels`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Red From | `red` | Red, Green, Blue, Opacity, Brightness, Red of the Other, Green of the Other, Blue of the Other, Opacity of the Other, Brightness of the Other, All, Nothing | Red |
| Green From | `green` | Red, Green, Blue, Opacity, Brightness, Red of the Other, Green of the Other, Blue of the Other, Opacity of the Other, Brightness of the Other, All, Nothing | Green |
| Blue From | `blue` | Red, Green, Blue, Opacity, Brightness, Red of the Other, Green of the Other, Blue of the Other, Opacity of the Other, Brightness of the Other, All, Nothing | Blue |
| Opacity From | `alpha` | Red, Green, Blue, Opacity, Brightness, Red of the Other, Green of the Other, Blue of the Other, Opacity of the Other, Brightness of the Other, All, Nothing | Opacity |
| Other Layer | `map` | a layer of the composition | none |
| Place of the Layer | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |

### Invert (Инверсия)

In projects: `invert`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Channel | `channel` | All Colours, Red, Green, Blue, Opacity, Lightness | All Colours |
| Amount | `amount` | 0 to 100 % | 100 % |

### Matte From a Layer (Мат из слоя)

In projects: `layer_matte`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Layer (None: This One) | `map` | a layer of the composition | none |
| Place of the Layer | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Matte From | `channel` | Opacity, Brightness, Red, Green, Blue | Opacity |
| Other Way Round | `invert` | on, off | off |
| Keep What Is Transparent | `keep_own` | on, off | on |

### Remove Black (Удаление чёрного фона)

In projects: `unmult`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Black Up To | `black` | 0 to 100 % | 0 % |

## Colour

### Auto Tones (Автотона)

In projects: `auto_tones`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Find | `way` | Levels, Contrast, Colour | Levels |
| Clip Black | `cut_black` | 0 to 49 % | 0.1 % |
| Clip White | `cut_white` | 0 to 49 % | 0.1 % |
| Amount | `amount` | 0 to 100 % | 100 % |

### Black & White (Чёрно-белое)

In projects: `black_white`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Reds | `reds` | -300 to 300 % | 40 % |
| Yellows | `yellows` | -300 to 300 % | 60 % |
| Greens | `greens` | -300 to 300 % | 40 % |
| Cyans | `cyans` | -300 to 300 % | 60 % |
| Blues | `blues` | -300 to 300 % | 20 % |
| Magentas | `magentas` | -300 to 300 % | 80 % |
| Tint | `toned` | on, off | off |
| Tint Colour | `tone` | a colour | 0.88, 0.8, 0.67, alpha 1 |

### Brightness & Contrast (Яркость и контраст)

In projects: `brightness_contrast`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Brightness | `brightness` | -100 to 100 % | 0 % |
| Contrast | `contrast` | -100 to 100 % | 0 % |
| Simple (Black and White Move Too) | `plain` | on, off | off |

### Change Colour (Изменение цвета)

In projects: `change_color`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.85, 0.25, 0.2, alpha 1 |
| Compare By | `by` | Red, Green, Blue, Hue, Colour Without Lightness | Hue |
| Tolerance | `tolerance` | 0 to 100 % | 10 % |
| Softness | `softness` | 0 to 100 % | 10 % |
| Hue | `hue` | -36000 to 36000° | 0° |
| Saturation | `saturation` | -100 to 100 % | 0 % |
| Lightness | `lightness` | -100 to 100 % | 0 % |
| Change All Other Colours | `others` | on, off | off |
| Show What Is Chosen | `show` | on, off | off |

### Channel Mixer (Микшер каналов)

In projects: `channel_mixer`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Red: Red | `red_red` | -200 to 200 % | 100 % |
| Red: Green | `red_green` | -200 to 200 % | 0 % |
| Red: Blue | `red_blue` | -200 to 200 % | 0 % |
| Red: Constant | `red_more` | -200 to 200 % | 0 % |
| Green: Red | `green_red` | -200 to 200 % | 0 % |
| Green: Green | `green_green` | -200 to 200 % | 100 % |
| Green: Blue | `green_blue` | -200 to 200 % | 0 % |
| Green: Constant | `green_more` | -200 to 200 % | 0 % |
| Blue: Red | `blue_red` | -200 to 200 % | 0 % |
| Blue: Green | `blue_green` | -200 to 200 % | 0 % |
| Blue: Blue | `blue_blue` | -200 to 200 % | 100 % |
| Blue: Constant | `blue_more` | -200 to 200 % | 0 % |
| Monochrome (as Red) | `one` | on, off | off |

### Colour Balance (Цветовой баланс)

In projects: `color_balance`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Shadows: Red | `shadow_red` | -100 to 100 % | 0 % |
| Shadows: Green | `shadow_green` | -100 to 100 % | 0 % |
| Shadows: Blue | `shadow_blue` | -100 to 100 % | 0 % |
| Midtones: Red | `middle_red` | -100 to 100 % | 0 % |
| Midtones: Green | `middle_green` | -100 to 100 % | 0 % |
| Midtones: Blue | `middle_blue` | -100 to 100 % | 0 % |
| Highlights: Red | `light_red` | -100 to 100 % | 0 % |
| Highlights: Green | `light_green` | -100 to 100 % | 0 % |
| Highlights: Blue | `light_blue` | -100 to 100 % | 0 % |
| Preserve Luminosity | `keep_light` | on, off | on |

### Colour Cycle (Цвета по кругу)

In projects: `color_cycle`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Tones From | `tones` | Lightness, Red, Green, Blue, Hue, Saturation, Alpha | Lightness |
| Turn | `turn` | -36000 to 36000° | 0° |
| Repeats | `repeats` | 0 to 100 | 1 |
| Number of Colours | `count` | 2 to 6 | 6 |
| Colour 1 | `color_1` | a colour | 1, 0, 0, alpha 1 |
| Colour 2 | `color_2` | a colour | 1, 1, 0, alpha 1 |
| Colour 3 | `color_3` | a colour | 0, 1, 0, alpha 1 |
| Colour 4 | `color_4` | a colour | 0, 1, 1, alpha 1 |
| Colour 5 | `color_5` | a colour | 0, 0, 1, alpha 1 |
| Colour 6 | `color_6` | a colour | 1, 0, 1, alpha 1 |
| Smoothness | `smoothness` | 0 to 100 % | 100 % |
| Amount | `amount` | 0 to 100 % | 100 % |

### Curves (Кривые)

In projects: `curves`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| All Colours | `all` | a curve from 0 to 1 | a straight line |
| Red | `red` | a curve from 0 to 1 | a straight line |
| Green | `green` | a curve from 0 to 1 | a straight line |
| Blue | `blue` | a curve from 0 to 1 | a straight line |
| Alpha | `alpha` | a curve from 0 to 1 | a straight line |

### Equalize (Выравнивание тонов)

In projects: `equalize`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Even Out | `way` | Brightness, Each Channel | Brightness |
| Amount | `amount` | 0 to 100 % | 100 % |

### Exposure (Экспозиция)

In projects: `exposure`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Stops | `stops` | -20 to 20 | 0 |
| Offset | `offset` | -10 to 10 | 0 |
| Gamma | `gamma` | 0.01 to 100 | 1 |
| Red: Stops | `red_stops` | -20 to 20 | 0 |
| Red: Offset | `red_offset` | -10 to 10 | 0 |
| Red: Gamma | `red_gamma` | 0.01 to 100 | 1 |
| Green: Stops | `green_stops` | -20 to 20 | 0 |
| Green: Offset | `green_offset` | -10 to 10 | 0 |
| Green: Gamma | `green_gamma` | 0.01 to 100 | 1 |
| Blue: Stops | `blue_stops` | -20 to 20 | 0 |
| Blue: Offset | `blue_offset` | -10 to 10 | 0 |
| Blue: Gamma | `blue_gamma` | 0.01 to 100 | 1 |

### Gamma, Pedestal and Gain (Гамма, подъём и усиление)

In projects: `gamma_gain`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Gamma | `gamma` | 0.01 to 100 | 1 |
| Pedestal | `pedestal` | -100 to 100 % | 0 % |
| Gain | `gain` | 0 to 100 | 1 |
| Red: Gamma | `red_gamma` | 0.01 to 100 | 1 |
| Red: Pedestal | `red_pedestal` | -100 to 100 % | 0 % |
| Red: Gain | `red_gain` | 0 to 100 | 1 |
| Green: Gamma | `green_gamma` | 0.01 to 100 | 1 |
| Green: Pedestal | `green_pedestal` | -100 to 100 % | 0 % |
| Green: Gain | `green_gain` | 0 to 100 | 1 |
| Blue: Gamma | `blue_gamma` | 0.01 to 100 | 1 |
| Blue: Pedestal | `blue_pedestal` | -100 to 100 % | 0 % |
| Blue: Gain | `blue_gain` | 0 to 100 | 1 |

### Grade (Цветокоррекция)

In projects: `grade`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Temperature | `temperature` | -100 to 100 % | 0 % |
| Tint | `tint` | -100 to 100 % | 0 % |
| Exposure | `exposure` | -20 to 20 | 0 |
| Contrast | `contrast` | -100 to 100 % | 0 % |
| Highlights | `highlights` | -100 to 100 % | 0 % |
| Shadows | `shadows` | -100 to 100 % | 0 % |
| Whites | `whites` | -100 to 100 % | 0 % |
| Blacks | `blacks` | -100 to 100 % | 0 % |
| Saturation | `saturation` | -100 to 400 % | 0 % |
| Vibrance | `vibrance` | -100 to 100 % | 0 % |
| Curve: All Colours | `curve` | a curve from 0 to 1 | a straight line |
| Curve: Red | `curve_red` | a curve from 0 to 1 | a straight line |
| Curve: Green | `curve_green` | a curve from 0 to 1 | a straight line |
| Curve: Blue | `curve_blue` | a curve from 0 to 1 | a straight line |
| Shadows: Tint | `shadow_wheel` | a place on a colour wheel | its middle |
| Shadows: Brightness | `shadow_level` | -100 to 100 % | 0 % |
| Midtones: Tint | `middle_wheel` | a place on a colour wheel | its middle |
| Midtones: Brightness | `middle_level` | -100 to 100 % | 0 % |
| Highlights: Tint | `light_wheel` | a place on a colour wheel | its middle |
| Highlights: Brightness | `light_level` | -100 to 100 % | 0 % |
| Second Colour | `second` | on, off | off |
| Which Colour | `second_color` | a colour | 0.85, 0.55, 0.4, alpha 1 |
| Hue Range | `second_hue` | 0 to 180° | 20° |
| Saturation Range | `second_strength` | 0 to 100 % | 30 % |
| Brightness Range | `second_light` | 0 to 100 % | 40 % |
| Range Softness | `second_softness` | 0 to 100 % | 20 % |
| Second: Hue | `second_turn` | -36000 to 36000° | 0° |
| Second: Saturation | `second_saturation` | -100 to 400 % | 0 % |
| Second: Exposure | `second_exposure` | -20 to 20 | 0 |
| Show What Is Chosen | `second_show` | on, off | off |
| Vignette | `vignette` | -100 to 100 % | 0 % |
| Vignette: Size | `vignette_size` | 0 to 100 % | 50 % |
| Vignette: Roundness | `vignette_round` | -100 to 100 % | 0 % |
| Vignette: Softness | `vignette_softness` | 0 to 100 % | 50 % |

### Hue/Saturation (Цветовой тон/Насыщенность)

In projects: `hue_saturation`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colours | `range` | All, Reds, Yellows, Greens, Cyans, Blues, Magentas | All |
| Hue | `hue` | -36000 to 36000° | 0° |
| Saturation | `saturation` | -100 to 1000 % | 0 % |
| Lightness | `lightness` | -100 to 100 % | 0 % |
| Colorize | `colorize` | on, off | off |
| Range Shift | `range_shift` | -180 to 180° | 0° |
| Range Width | `range_width` | 0 to 360° | 60° |
| Range Softness | `range_softness` | 0 to 180° | 30° |

### Leave One Colour (Оставить один цвет)

In projects: `leave_color`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.85, 0.25, 0.2, alpha 1 |
| Compare By | `by` | Red, Green, Blue, Hue, Colour Without Lightness | Hue |
| Tolerance | `tolerance` | 0 to 100 % | 10 % |
| Softness | `softness` | 0 to 100 % | 10 % |
| Amount | `amount` | 0 to 100 % | 100 % |

### Levels (Уровни)

In projects: `levels`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Channel | `channel` | All Colours, Red, Green, Blue, Alpha | All Colours |
| Input Black | `black` | -400 to 400 % | 0 % |
| Input White | `white` | -400 to 400 % | 100 % |
| Gamma | `gamma` | 0.01 to 100 | 1 |
| Output Black | `out_black` | -400 to 400 % | 0 % |
| Output White | `out_white` | -400 to 400 % | 100 % |
| Clip Below Black | `clip_black` | on, off | on |
| Clip Above White | `clip_white` | on, off | off |

### Apply LUT (Применить LUT)

In projects: `lut`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| File | `file` | a file | none |
| Amount | `amount` | 0 to 100 % | 100 % |

### Photo Filter (Фотофильтр)

In projects: `photo_filter`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.95, 0.6, 0.2, alpha 1 |
| Density | `density` | 0 to 100 % | 25 % |
| Preserve Luminosity | `keep_light` | on, off | on |

### Replace Colour (Замена цвета)

In projects: `replace_color`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.85, 0.25, 0.2, alpha 1 |
| Becomes | `into` | a colour | 0.15, 0.45, 0.85, alpha 1 |
| What Changes | `what` | Hue, Saturation and Lightness, Hue, Hue and Saturation, Hue and Lightness | Hue, Saturation and Lightness |
| Compare By | `by` | Red, Green, Blue, Hue, Colour Without Lightness | Hue |
| Tolerance | `tolerance` | 0 to 100 % | 10 % |
| Softness | `softness` | 0 to 100 % | 10 % |
| Show What Is Chosen | `show` | on, off | off |

### Selective Colour (Выборочная коррекция цвета)

In projects: `selective_color`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Method | `way` | Relative, Absolute | Relative |
| Reds: Cyan | `reds_cyan` | -100 to 100 % | 0 % |
| Reds: Magenta | `reds_magenta` | -100 to 100 % | 0 % |
| Reds: Yellow | `reds_yellow` | -100 to 100 % | 0 % |
| Reds: Black | `reds_black` | -100 to 100 % | 0 % |
| Yellows: Cyan | `yellows_cyan` | -100 to 100 % | 0 % |
| Yellows: Magenta | `yellows_magenta` | -100 to 100 % | 0 % |
| Yellows: Yellow | `yellows_yellow` | -100 to 100 % | 0 % |
| Yellows: Black | `yellows_black` | -100 to 100 % | 0 % |
| Greens: Cyan | `greens_cyan` | -100 to 100 % | 0 % |
| Greens: Magenta | `greens_magenta` | -100 to 100 % | 0 % |
| Greens: Yellow | `greens_yellow` | -100 to 100 % | 0 % |
| Greens: Black | `greens_black` | -100 to 100 % | 0 % |
| Cyans: Cyan | `cyans_cyan` | -100 to 100 % | 0 % |
| Cyans: Magenta | `cyans_magenta` | -100 to 100 % | 0 % |
| Cyans: Yellow | `cyans_yellow` | -100 to 100 % | 0 % |
| Cyans: Black | `cyans_black` | -100 to 100 % | 0 % |
| Blues: Cyan | `blues_cyan` | -100 to 100 % | 0 % |
| Blues: Magenta | `blues_magenta` | -100 to 100 % | 0 % |
| Blues: Yellow | `blues_yellow` | -100 to 100 % | 0 % |
| Blues: Black | `blues_black` | -100 to 100 % | 0 % |
| Magentas: Cyan | `magentas_cyan` | -100 to 100 % | 0 % |
| Magentas: Magenta | `magentas_magenta` | -100 to 100 % | 0 % |
| Magentas: Yellow | `magentas_yellow` | -100 to 100 % | 0 % |
| Magentas: Black | `magentas_black` | -100 to 100 % | 0 % |
| Whites: Cyan | `whites_cyan` | -100 to 100 % | 0 % |
| Whites: Magenta | `whites_magenta` | -100 to 100 % | 0 % |
| Whites: Yellow | `whites_yellow` | -100 to 100 % | 0 % |
| Whites: Black | `whites_black` | -100 to 100 % | 0 % |
| Neutrals: Cyan | `neutrals_cyan` | -100 to 100 % | 0 % |
| Neutrals: Magenta | `neutrals_magenta` | -100 to 100 % | 0 % |
| Neutrals: Yellow | `neutrals_yellow` | -100 to 100 % | 0 % |
| Neutrals: Black | `neutrals_black` | -100 to 100 % | 0 % |
| Blacks: Cyan | `blacks_cyan` | -100 to 100 % | 0 % |
| Blacks: Magenta | `blacks_magenta` | -100 to 100 % | 0 % |
| Blacks: Yellow | `blacks_yellow` | -100 to 100 % | 0 % |
| Blacks: Black | `blacks_black` | -100 to 100 % | 0 % |

### Shadows/Highlights (Тени/Света)

In projects: `shadows_highlights`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Shadows | `shadows` | 0 to 100 % | 50 % |
| Shadow Range | `shadow_tones` | 0 to 100 % | 50 % |
| Highlights | `highlights` | 0 to 100 % | 0 % |
| Highlight Range | `highlight_tones` | 0 to 100 % | 50 % |
| Radius | `radius` | 0 to 1000 px | 30 px |
| Colour Strength | `color` | -100 to 100 % | 0 % |

### Tint (Тонирование)

In projects: `tint`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Black Becomes | `black` | a colour | 0, 0, 0, alpha 1 |
| White Becomes | `white` | a colour | 1, 1, 1, alpha 1 |
| Amount | `amount` | 0 to 100 % | 100 % |

### Tritone (Тритонирование)

In projects: `tritone`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Shadows | `shadows` | a colour | 0, 0, 0, alpha 1 |
| Midtones | `middle` | a colour | 0.5, 0.38, 0.27, alpha 1 |
| Highlights | `highlights` | a colour | 1, 1, 1, alpha 1 |
| Amount | `amount` | 0 to 100 % | 100 % |

### Vibrance (Красочность)

In projects: `vibrance`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Vibrance | `vibrance` | -100 to 100 % | 0 % |
| Saturation | `saturation` | -100 to 100 % | 0 % |

## Expression Controls

### Angle Control (Управление: угол)

In projects: `angle_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Angle | `angle` | any angle | 0° |

### Checkbox Control (Управление: флажок)

In projects: `checkbox_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Checkbox | `checkbox` | on, off | off |

### Colour Control (Управление: цвет)

In projects: `color_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 1, 0, 0, alpha 1 |

### Menu Control (Управление: меню)

In projects: `dropdown_menu_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Menu | `menu` | one of the names, from 1 | 1 |
| Items | `items` | names, one in a line | 1, 2, 3 |

### Layer Control (Управление: слой)

In projects: `layer_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Layer | `layer` | a layer of the composition | none |

### Point Control (Управление: точка)

In projects: `point_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Point | `point` | a point | 50 %, 50 % of the layer |

### Slider Control (Управление: ползунок)

In projects: `slider_control`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Slider | `slider` | -1000000 to 1000000 | 0 |

## Distort

### Bend (Изгиб)

In projects: `bend`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Shape | `kind` | Arc, Lower Edge, Upper Edge, Arch, Barrel, Flag, Wave Inside, Fish, Rise, Inflate, Squeeze, Lower Shell, Upper Shell | Arc |
| Along | `axis` | The Width, The Height | The Width |
| Bend | `bend` | -100 to 100 % | 50 % |
| Lean to the Side | `horizontal` | -100 to 100 % | 0 % |
| Lean Back | `vertical` | -100 to 100 % | 0 % |

### Bezier Warp (Искажение Безье)

In projects: `bezier_warp`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Upper Left | `upper_left` | a point | 0 %, 0 % of the layer |
| Upper Edge: Left | `upper_edge_left` | a point | 33.3 %, 0 % of the layer |
| Upper Edge: Right | `upper_edge_right` | a point | 66.7 %, 0 % of the layer |
| Upper Right | `upper_right` | a point | 100 %, 0 % of the layer |
| Right Edge: Upper | `right_edge_upper` | a point | 100 %, 33.3 % of the layer |
| Right Edge: Lower | `right_edge_lower` | a point | 100 %, 66.7 % of the layer |
| Lower Right | `lower_right` | a point | 100 %, 100 % of the layer |
| Lower Edge: Right | `lower_edge_right` | a point | 66.7 %, 100 % of the layer |
| Lower Edge: Left | `lower_edge_left` | a point | 33.3 %, 100 % of the layer |
| Lower Left | `lower_left` | a point | 0 %, 100 % of the layer |
| Left Edge: Lower | `left_edge_lower` | a point | 0 %, 66.7 % of the layer |
| Left Edge: Upper | `left_edge_upper` | a point | 0 %, 33.3 % of the layer |

### Bulge (Выпуклость)

In projects: `bulge`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Horizontal Radius | `horizontal` | 0 to 10000 px | 200 px |
| Vertical Radius | `vertical` | 0 to 10000 px | 200 px |
| Amount | `amount` | -100 to 100 % | 50 % |

### Corner Pin (Закрепление углов)

In projects: `corner_pin`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Upper Left | `upper_left` | a point | 0 %, 0 % of the layer |
| Upper Right | `upper_right` | a point | 100 %, 0 % of the layer |
| Lower Left | `lower_left` | a point | 0 %, 100 % of the layer |
| Lower Right | `lower_right` | a point | 100 %, 100 % of the layer |

### Displacement Map (Карта смещения)

In projects: `displacement_map`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Map Layer | `map` | a layer of the composition | none |
| Map Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Horizontal By | `horizontal_by` | Red, Green, Blue, Alpha, Luminance, Lightness, Saturation, Hue, Off | Red |
| Horizontal, Most | `horizontal` | -10000 to 10000 px | 30 px |
| Vertical By | `vertical_by` | Red, Green, Blue, Alpha, Luminance, Lightness, Saturation, Hue, Off | Green |
| Vertical, Most | `vertical` | -10000 to 10000 px | 30 px |
| Wrap Around | `wrap` | on, off | off |

### Enlarge with Details (Увеличение с деталями)

In projects: `enlarge`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Scale | `scale` | 100 to 10000 % | 200 % |
| Detail | `detail` | 0 to 100 % | 50 % |
| Remove Noise | `noise` | 0 to 100 % | 0 % |

### Lens Distortion (Искажение объектива)

In projects: `lens_distortion`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Field of View | `field_of_view` | 0 to 170° | 60° |
| Straighten | `reverse` | on, off | off |
| Measured Along | `along` | Width, Height, Diagonal | Width |
| Centre | `center` | a point | 50 %, 50 % of the layer |

### Magnify (Лупа)

In projects: `magnify`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Magnification | `magnification` | 1 to 10000 % | 150 % |
| Size | `size` | 0 to 10000 px | 150 px |
| Grows with Magnification | `link` | Nothing, Size, Size and Feather | Nothing |
| Shape | `shape` | Circle, Square | Circle |
| Feather | `feather` | 0 to 10000 px | 0 px |
| Opacity | `opacity` | 0 to 100 % | 100 % |
| Blending Mode | `blend` | Normal, Darken, Multiply, Color Burn, Linear Burn, Darker Color, Add, Lighten, Screen, Color Dodge, Lighter Color, Overlay, Soft Light, Hard Light, Linear Light, Vivid Light, Pin Light, Hard Mix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity | Normal |

### Mesh Warp (Искажение сеткой)

In projects: `mesh_warp`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Mesh | `mesh` | a mesh over the layer | 4 by 4 even cells |

### Mirror (Зеркало)

In projects: `mirror`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Angle | `angle` | any angle | 0° |

### Motion Tile (Плитка)

In projects: `motion_tile`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Tile Centre | `center` | a point | 50 %, 50 % of the layer |
| Tile Width | `tile_width` | 1 to 1000 % | 100 % |
| Tile Height | `tile_height` | 1 to 1000 % | 100 % |
| Output Width | `output_width` | 0 to 3000 % | 100 % |
| Output Height | `output_height` | 0 to 3000 % | 100 % |
| Mirror Edges | `mirror` | on, off | off |
| Phase | `phase` | -360000 to 360000° | 0° |
| Shift Rows | `rows` | on, off | off |

### Offset (Смещение)

In projects: `offset`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| New Centre | `center` | a point | 50 %, 50 % of the layer |
| Original | `original` | 0 to 100 % | 0 % |

### Polar Coordinates (Полярные координаты)

In projects: `polar`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Conversion | `kind` | Layer to Disc, Disc to Layer | Layer to Disc |
| Amount | `amount` | 0 to 100 % | 100 % |

### Reshape (Превращение контура)

In projects: `reshape`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| First Outline | `first` | a mask of the layer | none |
| Second Outline | `second` | a mask of the layer | none |
| Limit | `limit` | a mask of the layer | none |
| Amount | `amount` | 0 to 100 % | 100 % |
| Shift Along the Outline | `shift` | -100 to 100 % | 0 % |

### Ripple (Круги на воде)

In projects: `ripple`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Radius | `radius` | 0 to 10000 | 400 |
| Type | `kind` | Straight, With a Swirl | Straight |
| Wave Width | `width` | 1 to 10000 | 60 |
| Wave Height | `height` | -1000 to 1000 | 15 |
| Phase | `phase` | -360000 to 360000° | 0° |

### Rolling Shutter Correction (Исправить построчный затвор)

In projects: `rolling_shutter`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Time from First to Last Row | `rate` | 0 to 100 % | 50 % |
| Last Row Is | `scan` | At the Bottom, At the Top, On the Right, On the Left | At the Bottom |
| Go By | `method` | Camera Motion, Motion of Each Pixel | Camera Motion |
| Fill the Edges | `fill` | on, off | on |

### Smear (Размазывание)

In projects: `smear`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Part | `part` | a mask of the layer | none |
| Path | `way` | a mask of the layer | none |
| Amount | `amount` | 0 to 100 % | 100 % |
| Reach | `reach` | 0 to 10000 px | 60 px |
| Turn | `turn` | -3600 to 3600° | 0° |
| Size at the End | `size` | 1 to 1000 % | 100 % |

### Spherize (Сфера)

In projects: `spherize`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Radius | `radius` | 0 to 10000 px | 300 px |
| Amount | `amount` | -100 to 100 % | 100 % |

### Transform (Трансформация)

In projects: `transform`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Anchor Point | `anchor` | a point | 50 %, 50 % of the layer |
| Position | `position` | a point | 50 %, 50 % of the layer |
| Uniform Scale | `uniform` | on, off | on |
| Scale | `scale` | -10000 to 10000 % | 100 % |
| Scale Width | `scale_width` | -10000 to 10000 % | 100 % |
| Skew | `skew` | -85 to 85° | 0° |
| Skew Axis | `skew_axis` | -360000 to 360000° | 0° |
| Rotation | `rotation` | -360000 to 360000° | 0° |
| Opacity | `opacity` | 0 to 100 % | 100 % |

### Turbulent Displace (Турбулентное смещение)

In projects: `turbulent_displace`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Type | `kind` | Turbulent, Twist, Bulge, Horizontal, Vertical | Turbulent |
| Amount | `amount` | -10000 to 10000 px | 50 px |
| Size | `size` | 1 to 10000 | 100 |
| Offset | `offset` | a point | 0 %, 0 % of the layer |
| Complexity | `complexity` | 1 to 6 | 2 |
| Evolution | `evolution` | -360000 to 360000° | 0° |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Edges That Stay | `pin` | None, All, Left and Right, Top and Bottom, Left, Top, Right, Bottom | None |

### Twirl (Скручивание)

In projects: `twirl`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Radius | `radius` | 0 to 10000 px | 300 px |
| Angle | `angle` | -360000 to 360000° | 90° |

### Wave (Волна)

In projects: `wave`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Type | `kind` | Sine, Triangle, Square, Sawtooth, Half Circles, Random | Sine |
| Wave Height | `height` | -1000 to 1000 | 15 |
| Wave Width | `width` | 1 to 10000 | 80 |
| Direction | `direction` | any angle | 90° |
| Phase | `phase` | -360000 to 360000° | 0° |
| Edges That Stay | `pin` | None, All, Left and Right, Top and Bottom, Left, Top, Right, Bottom | None |

## Generate

### Beam (Луч)

In projects: `beam`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Start | `start` | a point | 10 %, 50 % of the layer |
| End | `end` | a point | 90 %, 50 % of the layer |
| Length | `length` | 0 to 100 % | 40 % |
| Time | `time` | 0 to 100 % | 50 % |
| Width at the Start | `start_width` | 0 to 10000 | 10 |
| Width at the End | `end_width` | 0 to 10000 | 20 |
| Softness | `softness` | 0 to 100 % | 50 % |
| Inside Colour | `inside` | a colour | 1, 1, 1, alpha 1 |
| Edge Colour | `outside` | a colour | 1, 0.25, 0.2, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Cells (Клетки)

In projects: `cells`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Type | `kind` | Bubbles, Borders, Plates, Diamonds, Squares, Facets | Bubbles |
| Size | `size` | 1 to 10000 | 80 |
| Offset | `offset` | a point | 0 %, 0 % of the layer |
| Disorder | `disorder` | 0 to 100 % | 100 % |
| Contrast | `contrast` | 0 to 10000 % | 100 % |
| Invert | `invert` | on, off | off |
| Evolution | `evolution` | -360000 to 360000° | 0° |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Dark Colour | `dark` | a colour | 0, 0, 0, alpha 1 |
| Bright Colour | `bright` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |
| Blending Mode | `mode` | Normal, Darken, Multiply, Color Burn, Linear Burn, Darker Color, Add, Lighten, Screen, Color Dodge, Lighter Color, Overlay, Soft Light, Hard Light, Linear Light, Vivid Light, Pin Light, Hard Mix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity | Normal |

### Checkerboard (Шахматная доска)

In projects: `checkerboard`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Anchor | `anchor` | a point | 50 %, 50 % of the layer |
| Cell Width | `width` | 1 to 10000 | 80 |
| Cell Height | `height` | 1 to 10000 | 80 |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Ellipse (Эллипс)

In projects: `ellipse`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Width | `width` | 0 to 10000 | 400 |
| Height | `height` | 0 to 10000 | 400 |
| Ring Thickness | `thickness` | 0 to 10000 | 0 |
| Feather | `feather` | 0 to 10000 | 0 |
| Invert | `invert` | on, off | off |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Fill (Заливка)

In projects: `fill`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.9, 0.25, 0.2, alpha 1 |
| Amount | `amount` | 0 to 100 % | 100 % |
| Fill | `within` | The Whole Layer, Inside the Mask, Around the Mask | The Whole Layer |
| Mask | `mask` | a mask of the layer | all of them |
| Feather | `feather` | 0 to 1000 px | 0 px |

### Four-Colour Gradient (Градиент из 4 цветов)

In projects: `four_colors`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Point 1 | `point_1` | a point | 10 %, 10 % of the layer |
| Colour 1 | `color_1` | a colour | 1, 0.8, 0.25, alpha 1 |
| Point 2 | `point_2` | a point | 90 %, 10 % of the layer |
| Colour 2 | `color_2` | a colour | 0.1, 0.7, 0.6, alpha 1 |
| Point 3 | `point_3` | a point | 10 %, 90 % of the layer |
| Colour 3 | `color_3` | a colour | 0.9, 0.25, 0.35, alpha 1 |
| Point 4 | `point_4` | a point | 90 %, 90 % of the layer |
| Colour 4 | `color_4` | a colour | 0.2, 0.3, 0.9, alpha 1 |
| Softness | `softness` | 0 to 100 % | 50 % |
| Scatter | `scatter` | 0 to 100 % | 0 % |
| Amount | `amount` | 0 to 100 % | 100 % |
| Blending Mode | `blend` | Normal, Darken, Multiply, Color Burn, Linear Burn, Darker Color, Add, Lighten, Screen, Color Dodge, Lighter Color, Overlay, Soft Light, Hard Light, Linear Light, Vivid Light, Pin Light, Hard Mix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity | Normal |

### Gradient (Градиент)

In projects: `gradient`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Start | `start` | a point | 50 %, 0 % of the layer |
| Start Colour | `start_color` | a colour | 0, 0, 0, alpha 1 |
| End | `end` | a point | 50 %, 100 % of the layer |
| End Colour | `end_color` | a colour | 1, 1, 1, alpha 1 |
| Shape | `shape` | Linear, Radial | Linear |
| Scatter | `scatter` | 0 to 100 % | 0 % |
| Amount | `amount` | 0 to 100 % | 100 % |

### Grid (Сетка)

In projects: `grid`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Anchor | `anchor` | a point | 50 %, 50 % of the layer |
| Cell Width | `width` | 1 to 10000 | 100 |
| Cell Height | `height` | 1 to 10000 | 100 |
| Line Width | `border` | 0 to 10000 | 4 |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Lens Flare (Блик объектива)

In projects: `lens_flare`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Light | `light` | a point | 30 %, 30 % of the layer |
| Size | `size` | 1 to 10000 | 500 |
| Brightness | `brightness` | 0 to 1000 % | 100 % |
| Colour | `color` | a colour | 1, 0.75, 0.45, alpha 1 |
| Rays | `rays` | 0 to 64 | 8 |
| Turn of the Rays | `turn` | any angle | 0° |
| Reflections | `ghosts` | 0 to 100 % | 60 % |
| Mode | `blend` | Add, Screen, Without the Layer, Lighten, Color Dodge | Add |
| Lens | `lens` | Classic, Wide, Long, Anamorphic | Classic |

### Lightning (Молния)

In projects: `lightning`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Start | `start` | a point | 50 %, 5 % of the layer |
| End | `end` | a point | 50 %, 95 % of the layer |
| Amplitude | `amplitude` | 0 to 100 % | 20 % |
| Detail | `detail` | 1 to 7 | 5 |
| Branches | `branches` | 0 to 8 | 4 |
| Width | `width` | 0 to 10000 | 5 |
| Glow Radius | `glow` | 0 to 10000 | 60 |
| Core Colour | `core` | a colour | 1, 1, 1, alpha 1 |
| Glow Colour | `color` | a colour | 0.35, 0.55, 1, alpha 1 |
| Evolution | `evolution` | -360000 to 360000° | 0° |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Mask Stroke (Обводка маски)

In projects: `mask_stroke`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Mask | `mask` | a mask of the layer | all of them |
| One Mask after Another | `in_turn` | on, off | on |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Width | `width` | 0 to 10000 | 8 |
| Softness | `softness` | 0 to 100 % | 0 % |
| Spacing of Dabs | `spacing` | 0 to 10000 % | 0 % |
| Start | `start` | 0 to 100 % | 0 % |
| End | `end` | 0 to 100 % | 100 % |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer, Reveals the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Numbers (Числа)

In projects: `numbers`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Format | `format` | Number, Hexadecimal, Time | Number |
| Value | `value` | -1000000000000 to 1000000000000 | 0 |
| Decimals | `decimals` | 0 to 9 | 0 |
| Least Digits | `digits` | 1 to 20 | 1 |
| Group Thousands | `grouped` | on, off | off |
| Show Plus | `plus` | on, off | off |
| Random Change | `random` | 0 to 1000000000000 | 0 |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Font | `font` | Regular, Medium, Semibold, Monospaced | Medium |
| Size | `size` | 1 to 10000 | 120 |
| Tracking | `tracking` | -1000 to 10000 | 0 |
| Position | `position` | a point | 50 %, 50 % of the layer |
| Alignment | `justify` | Left, Centre, Right | Centre |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Spreading Rings (Расходящиеся кольца)

In projects: `rings`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Shape | `shape` | Circle, Polygon, Star | Circle |
| Sides | `sides` | 3 to 64 | 5 |
| Inner Radius | `depth` | 5 to 100 % | 50 % |
| Angle | `angle` | any angle | 0° |
| Turn per Second | `spin` | -360000 to 360000° | 0° |
| Rings per Second | `rate` | 0.01 to 100 | 2 |
| Speed | `speed` | 1 to 10000 | 200 |
| Lifetime, Seconds | `lasts` | 0.01 to 1000 | 3 |
| Width at the Start | `start_width` | 0 to 10000 | 10 |
| Width at the End | `end_width` | 0 to 10000 | 2 |
| Fade In | `fade_in` | 0 to 100 % | 0 % |
| Fade Out | `fade_out` | 0 to 100 % | 50 % |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Running Lights (Бегущие огни)

In projects: `running_lights`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Mask | `mask` | a mask of the layer | all of them |
| One Mask after Another | `in_turn` | on, off | off |
| Number of Lights | `count` | 1 to 1000 | 6 |
| Length | `length` | 0 to 100 % | 60 % |
| Way Travelled | `turn` | -360000 to 360000° | 0° |
| Unevenness | `uneven` | 0 to 100 % | 0 % |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Width | `width` | 0 to 10000 | 8 |
| Softness | `softness` | 0 to 100 % | 50 % |
| Fading Tail | `tail` | 0 to 100 % | 100 % |
| Colour | `color` | a colour | 1, 0.8, 0.3, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Scribble (Штриховка)

In projects: `scribble`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Mask | `mask` | a mask of the layer | all of them |
| One Mask after Another | `in_turn` | on, off | on |
| Angle | `angle` | -360000 to 360000° | 45° |
| Gap between Strokes | `gap` | 0.5 to 10000 | 14 |
| Width | `width` | 0 to 10000 | 5 |
| Softness | `softness` | 0 to 100 % | 0 % |
| Wander | `wander` | 0 to 100 % | 15 % |
| Roundness of Turns | `round` | 0 to 100 % | 50 % |
| Evolution | `evolution` | -360000 to 360000° | 0° |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Start | `start` | 0 to 100 % | 0 % |
| End | `end` | 0 to 100 % | 100 % |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Sound Spectrum (Спектр звука)

In projects: `sound_spectrum`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Sound of | `sound` | a layer of the composition that sounds | the layer itself |
| Channel | `channel` | Both, Left, Right | Both |
| Start | `start` | a point | 10 %, 50 % of the layer |
| End | `end` | a point | 90 %, 50 % of the layer |
| Shape | `form` | Line, Circle around the Start, Along a Mask | Line |
| Mask | `mask` | a mask of the layer | all of them |
| Style | `style` | Bars, Line, Dots | Bars |
| Side | `side` | Both, Above, Below | Both |
| Number of Bars | `bars` | 1 to 1024 | 64 |
| Lowest Frequency, Hz | `low` | 1 to 24000 | 40 |
| Highest Frequency, Hz | `high` | 1 to 24000 | 12000 |
| Frequencies Spread | `scale` | By Octaves, Evenly in Hertz | By Octaves |
| Quietest Level, dB below Full | `range` | 1 to 120 | 60 |
| Averaged over, ms | `window` | 1 to 1000 | 90 |
| Height | `height` | 0 to 10000 | 200 |
| Thickness | `thickness` | 0 to 10000 | 8 |
| Softness | `softness` | 0 to 100 % | 0 % |
| Color | `color` | a colour | 1, 1, 1, alpha 1 |
| Color at Full Height | `color_end` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Sound Wave (Волна звука)

In projects: `sound_wave`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Sound of | `sound` | a layer of the composition that sounds | the layer itself |
| Channel | `channel` | Both, Left, Right | Both |
| Start | `start` | a point | 10 %, 50 % of the layer |
| End | `end` | a point | 90 %, 50 % of the layer |
| Shape | `form` | Line, Circle around the Start, Along a Mask | Line |
| Mask | `mask` | a mask of the layer | all of them |
| Style | `style` | Line, Bars, Dots | Line |
| Number of Points | `points` | 1 to 1024 | 256 |
| Length Shown, ms | `window` | 1 to 1000 | 50 |
| Height | `height` | 0 to 10000 | 200 |
| Thickness | `thickness` | 0 to 10000 | 3 |
| Softness | `softness` | 0 to 100 % | 0 % |
| Color | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Timecode (Таймкод)

In projects: `timecode`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Format | `format` | Timecode, Frames, Seconds | Timecode |
| Count From | `clock` | Start of Composition, Start of Layer | Start of Composition |
| Frames per Second (0: as in Composition) | `rate` | 0 to 1000 | 0 |
| Drop Frame | `drop` | on, off | off |
| Number of the First Frame | `start` | -1000000000 to 1000000000 | 0 |
| Size | `size` | 1 to 10000 | 48 |
| Position | `position` | a point | 50 %, 92 % of the layer |
| Alignment | `justify` | Left, Centre, Right | Centre |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Box Colour | `box_color` | a colour | 0, 0, 0, alpha 1 |
| Box Opacity | `box` | 0 to 100 % | 60 % |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

### Writing Brush (Пишущая кисть)

In projects: `write_on`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Brush Position | `brush` | a point | 50 %, 50 % of the layer |
| Width | `width` | 0 to 10000 | 12 |
| Softness | `softness` | 0 to 100 % | 20 % |
| Spacing of Dabs | `spacing` | 0 to 10000 % | 0 % |
| Stays, Seconds | `lasts` | 0 to 10000 | 0 |
| Fade with Age | `fade` | 0 to 100 % | 0 % |
| Colour | `color` | a colour | 1, 1, 1, alpha 1 |
| Drawn | `blend` | Over the Layer, Where the Layer Is, Without the Layer | Over the Layer |
| Amount | `amount` | 0 to 100 % | 100 % |

## Keying

### Colour Key (Удаление цвета)

In projects: `color_key`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0.15, 0.65, 0.25, alpha 1 |
| Tolerance | `tolerance` | 0 to 100 % | 10 % |
| Softness | `softness` | 0 to 100 % | 10 % |
| Keep Only This Colour | `invert` | on, off | off |
| Move Edge | `shift` | -100 to 100 px | 0 px |
| Edge Softness | `edge_softness` | 0 to 100 px | 0 px |
| Leave the Sides of the Layer | `sides` | on, off | on |
| Show | `view` | Result, What Is Kept | Result |

### Matte From Objects (Мат из объектов)

In projects: `cryptomatte`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Layer With Objects (None: This One) | `layer` | a layer whose file has objects | the layer itself |
| Group | `group` | a set of objects in the file | the first |
| Objects | `objects` | names of objects, one in a line | none |
| Invert | `invert` | on, off | off |
| Show | `view` | Result, What Is Kept, All Objects in Colours | Result |

### Difference Key (Удаление по разнице)

In projects: `difference_key`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Compare With | `map` | a layer of the composition | none |
| Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Tolerance | `tolerance` | 0 to 100 % | 10 % |
| Softness | `softness` | 0 to 100 % | 10 % |
| Keep What Is Alike | `invert` | on, off | off |
| Move Edge | `shift` | -100 to 100 px | 0 px |
| Edge Softness | `edge_softness` | 0 to 100 px | 0 px |
| Leave the Sides of the Layer | `sides` | on, off | on |
| Show | `view` | Result, What Is Kept | Result |

### Brightness Key (Удаление по яркости)

In projects: `luma_key`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| By | `channel` | Brightness, Red, Green, Blue, Alpha | Brightness |
| Keep From | `low` | 0 to 100 % | 20 % |
| Softness Below | `low_softness` | 0 to 100 % | 10 % |
| Keep Up To | `high` | 0 to 100 % | 100 % |
| Softness Above | `high_softness` | 0 to 100 % | 10 % |
| Invert | `invert` | on, off | off |
| Move Edge | `shift` | -100 to 100 px | 0 px |
| Edge Softness | `edge_softness` | 0 to 100 px | 0 px |
| Leave the Sides of the Layer | `sides` | on, off | on |
| Show | `view` | Result, What Is Kept | Result |

### Clean Matte (Чистка мата)

In projects: `matte_clean`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Transparent Up To | `clip_black` | 0 to 100 % | 5 % |
| Opaque From | `clip_white` | 0 to 100 % | 95 % |
| Remove Specks Up To | `specks` | 0 to 100 px | 4 px |
| Fill Holes Up To | `holes` | 0 to 100 px | 4 px |
| Show | `view` | Result, Matte | Result |

### Matte Edge (Край мата)

In projects: `matte_edge`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Move Edge | `shift` | -100 to 100 px | -1 px |
| Softness | `softness` | 0 to 100 px | 0 px |
| Then Move It Again | `second_shift` | -100 to 100 px | 0 px |
| Leave the Sides of the Layer | `sides` | on, off | on |
| Show | `view` | Result, Matte | Result |

### Steady Matte (Спокойный мат)

In projects: `matte_steady`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Frames to Each Side | `frames` | 1 to 3 | 1 |
| Amount | `amount` | 0 to 100 % | 100 % |
| Largest Tremble | `limit` | 0 to 100 % | 40 % |
| Show | `view` | Result, Matte | Result |

### Colour Range Key (Удаление диапазона цветов)

In projects: `range_key`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Hue | `hue` | -36000 to 36000° | 120° |
| Hue Range | `hue_width` | 0 to 360° | 80° |
| Saturation From | `saturation_low` | 0 to 100 % | 25 % |
| Saturation To | `saturation_high` | 0 to 100 % | 100 % |
| Brightness From | `brightness_low` | 0 to 100 % | 10 % |
| Brightness To | `brightness_high` | 0 to 100 % | 100 % |
| Softness | `softness` | 0 to 100 % | 10 % |
| Keep Only This Range | `invert` | on, off | off |
| Move Edge | `shift` | -100 to 100 px | 0 px |
| Edge Softness | `edge_softness` | 0 to 100 px | 0 px |
| Leave the Sides of the Layer | `sides` | on, off | on |
| Show | `view` | Result, What Is Kept | Result |

### Green Screen Key (Удаление зелёного фона)

In projects: `screen_key`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Screen Colour | `color` | a colour | 0.15, 0.65, 0.25, alpha 1 |
| Protect Other Colours | `protect` | 0 to 100 % | 100 % |
| Strength | `gain` | 0 to 400 % | 100 % |
| Edge Width | `edge` | 0 to 50 px | 4 px |
| Clear Below | `clip_black` | 0 to 100 % | 0 % |
| Solid Above | `clip_white` | 0 to 100 % | 100 % |
| Move Edge | `shift` | -100 to 100 px | 0 px |
| Edge Softness | `edge_softness` | 0 to 100 px | 0 px |
| Leave the Sides of the Layer | `sides` | on, off | on |
| Show | `view` | Result, What Is Kept | Result |

### Spill Removal (Удаление отсвета фона)

In projects: `spill`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Screen Colour | `color` | a colour | 0.15, 0.65, 0.25, alpha 1 |
| Amount | `amount` | 0 to 200 % | 100 % |
| Protect Other Colours | `protect` | 0 to 100 % | 100 % |
| Keep the Brightness | `keep_light` | on, off | on |
| Colour of the Light | `tint` | a colour | 1, 1, 1, alpha 1 |

## Noise & Grain

### Curl Noise (Струящийся шум)

In projects: `curl_noise`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Size | `size` | 1 to 10000 | 250 |
| Offset | `offset` | a point | 0 %, 0 % of the layer |
| Thickness | `thickness` | 0.5 to 1000 | 6 |
| Length | `length` | 0 to 100 % | 50 % |
| Contrast | `contrast` | 0 to 10000 % | 100 % |
| Brightness | `brightness` | -1000 to 1000 % | 0 % |
| Invert | `invert` | on, off | off |
| Evolution | `evolution` | -360000 to 360000° | 0° |
| Loop, Turns | `cycle` | 0 to 100 | 0 |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Amount | `amount` | 0 to 100 % | 100 % |
| Blending Mode | `blend` | Normal, Darken, Multiply, Color Burn, Linear Burn, Darker Color, Add, Lighten, Screen, Color Dodge, Lighter Color, Overlay, Soft Light, Hard Light, Linear Light, Vivid Light, Pin Light, Hard Mix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity | Normal |

### Dust & Scratches (Пыль и царапины)

In projects: `dust_and_scratches`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 200 px | 2 px |
| Threshold | `threshold` | 0 to 100 % | 10 % |

### Fractal Noise (Фрактальный шум)

In projects: `fractal_noise`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Type | `kind` | Basic, Turbulent, Ridged, Blocks, Veins, Terraces | Basic |
| Invert | `invert` | on, off | off |
| Contrast | `contrast` | 0 to 10000 % | 100 % |
| Brightness | `brightness` | -1000 to 1000 % | 0 % |
| Size | `size` | 1 to 10000 | 100 |
| Stretch | `stretch` | 1 to 10000 % | 100 % |
| Rotation | `rotation` | -360000 to 360000° | 0° |
| Offset | `offset` | a point | 0 %, 0 % of the layer |
| Complexity | `complexity` | 1 to 10 | 6 |
| Detail Strength | `influence` | 0 to 100 % | 60 % |
| Detail Size | `detail` | 10 to 100 % | 50 % |
| Evolution | `evolution` | -360000 to 360000 | 0 |
| Loop, Turns | `cycle` | 0 to 100 | 0 |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Amount | `amount` | 0 to 100 % | 100 % |
| Blending Mode | `blend` | Normal, Darken, Multiply, Color Burn, Linear Burn, Darker Color, Add, Lighten, Screen, Color Dodge, Lighter Color, Overlay, Soft Light, Hard Light, Linear Light, Vivid Light, Pin Light, Hard Mix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity | Normal |

### Add Grain (Добавить зерно)

In projects: `grain`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Amount | `amount` | 0 to 1000 % | 5 % |
| Size | `size` | 0.5 to 100 | 1.5 |
| Color | `color` | 0 to 100 % | 50 % |
| Shadows | `shadows` | 0 to 400 % | 100 % |
| Midtones | `midtones` | 0 to 400 % | 100 % |
| Highlights | `highlights` | 0 to 400 % | 50 % |
| New in Every Frame | `moves` | on, off | on |
| Random Seed | `seed` | 0 to 100000 | 0 |

### Match Grain (Подогнать зерно)

In projects: `match_grain`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Grain Like | `like` | a layer of the composition | none |
| Position | `place` | Stretched to Fit, As in Composition | Stretched to Fit |
| Amount | `amount` | 0 to 1000 % | 100 % |
| Color | `color` | 0 to 400 % | 100 % |
| New in Every Frame | `moves` | on, off | on |
| Random Seed | `seed` | 0 to 100000 | 0 |

### Median (Медиана)

In projects: `median`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Radius | `radius` | 0 to 200 px | 2 px |
| Alpha Too | `alpha` | on, off | off |

### Noise (Шум)

In projects: `noise`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Amount | `amount` | 0 to 1000 % | 10 % |
| Type | `kind` | Uniform, Gaussian | Uniform |
| Color | `color` | on, off | on |
| New in Every Frame | `moves` | on, off | on |
| Random Seed | `seed` | 0 to 100000 | 0 |

### Remove Grain (Убрать зерно)

In projects: `remove_grain`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Brightness Grain | `amount` | 0 to 1000 % | 100 % |
| Color Grain | `color` | 0 to 1000 % | 100 % |
| Use Neighboring Frames | `frames` | on, off | on |
| View | `view` | Result, What Is Removed | Result |

### Turbulent Noise (Вихревой шум)

In projects: `turbulent_noise`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Size | `size` | 1 to 10000 | 150 |
| Offset | `offset` | a point | 0 %, 0 % of the layer |
| Swirl | `swirl` | 0 to 1000 % | 100 % |
| Complexity | `complexity` | 1 to 10 | 6 |
| Detail Strength | `influence` | 0 to 100 % | 60 % |
| Detail Size | `detail` | 10 to 100 % | 50 % |
| Contrast | `contrast` | 0 to 10000 % | 100 % |
| Brightness | `brightness` | -1000 to 1000 % | 0 % |
| Invert | `invert` | on, off | off |
| Evolution | `evolution` | -360000 to 360000° | 0° |
| Loop, Turns | `cycle` | 0 to 100 | 0 |
| Random Seed | `seed` | 0 to 100000 | 0 |
| Amount | `amount` | 0 to 100 % | 100 % |
| Blending Mode | `blend` | Normal, Darken, Multiply, Color Burn, Linear Burn, Darker Color, Add, Lighten, Screen, Color Dodge, Lighter Color, Overlay, Soft Light, Hard Light, Linear Light, Vivid Light, Pin Light, Hard Mix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity | Normal |

## Stylize

### Drop Shadow (Тень)

In projects: `drop_shadow`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Colour | `color` | a colour | 0, 0, 0, alpha 1 |
| Opacity | `opacity` | 0 to 100 % | 50 % |
| Direction | `direction` | any angle | 135° |
| Distance | `distance` | 0 to 2000 px | 12 px |
| Softness | `softness` | 0 to 2000 px | 18 px |
| Shadow Only | `only` | on, off | off |

### Glow (Свечение)

In projects: `glow`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Threshold | `threshold` | 0 to 100 % | 60 % |
| Radius | `radius` | 0 to 2000 px | 40 px |
| Intensity | `intensity` | 0 to 1000 % | 100 % |
| Colours | `colors` | Of the Layer, Chosen | Of the Layer |
| Colour | `color` | a colour | 1, 0.72, 0.3, alpha 1 |
| Mode | `mode` | Add, Screen | Add |
| Glow Only | `only` | on, off | off |

## Time

### Echo (Эхо)

In projects: `echo`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Seconds Between Echoes | `delay` | -10 to 10 | 0.08 |
| Number of Echoes | `count` | 0 to 64 | 6 |
| Strength of the First | `strength` | 0 to 100 % | 70 % |
| Each Is Weaker By | `fade` | 0 to 100 % | 30 % |
| How They Are Laid | `mode` | Behind the Layer, In Front of the Layer, Added, Screen, The Lighter One, The Darker One, Average | Behind the Layer |

### Motion Blur from the Picture (Размытие движения по картинке)

In projects: `motion_trail`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Shutter Angle | `shutter` | 0 to 720° | 180° |

### Posterize Time (Рваное движение)

In projects: `posterize_time`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Pictures a Second | `rate` | 0.1 to 240 | 12 |

### Time Displacement (Смещение во времени)

In projects: `time_displacement`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Map Layer (None: This One) | `map` | a layer of the composition | none |
| Map Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Seconds for Black and White | `time` | -10 to 10 | 0.5 |
| Moments a Second | `steps` | 1 to 60 | 25 |
| Blend Between Moments | `mix` | on, off | off |

## Transitions

### Blinds (Жалюзи)

In projects: `blinds`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Direction | `angle` | any angle | 180° |
| Slat Width | `width` | 1 to 10000 px | 60 px |
| Feather | `feather` | 0 to 10000 px | 0 px |

### Block Dissolve (Растворение блоками)

In projects: `block_dissolve`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Block Width | `width` | 1 to 10000 px | 32 px |
| Block Height | `height` | 1 to 10000 px | 32 px |
| Feather | `feather` | 0 to 100 % | 0 % |
| Softness | `softness` | 0 to 100 % | 0 % |
| Random Seed | `seed` | 0 to 100000 | 0 |

### Turning Cards (Поворот карточек)

In projects: `cards`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Columns | `columns` | 1 to 200 | 8 |
| Rows | `rows` | 1 to 200 | 5 |
| Turn | `turn` | Right, Left, Down, Up, Random | Right |
| Order | `order` | Right, Left, Down, Up, Random | Right |
| Time per Card | `together` | 1 to 100 % | 50 % |
| Perspective | `perspective` | 0 to 100 % | 50 % |
| Shading | `shade` | 0 to 100 % | 40 % |
| Layer on the Back | `back` | a layer of the composition | none |
| Back Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |
| Random Seed | `seed` | 0 to 100000 | 0 |

### Gradient Wipe (Градиентная шторка)

In projects: `gradient_wipe`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Softness | `softness` | 0 to 100 % | 0 % |
| Bright First | `invert` | on, off | off |
| Map Layer | `map` | a layer of the composition | none |
| Map Placement | `place` | Stretched over the Layer, In Its Place | Stretched over the Layer |

### Iris (Диафрагма)

In projects: `iris`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Way | `way` | Opens, Closes | Opens |
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Points | `points` | 3 to 100 | 6 |
| Star Depth | `star` | 0 to 95 % | 0 % |
| Angle | `angle` | any angle | 0° |
| Feather | `feather` | 0 to 10000 px | 0 px |

### Linear Wipe (Линейная шторка)

In projects: `linear_wipe`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Direction | `angle` | any angle | 90° |
| Feather | `feather` | 0 to 10000 px | 0 px |

### Radial Wipe (Радиальная шторка)

In projects: `radial_wipe`.

| Parameter | In projects | Values | Default |
|---|---|---|---|
| Completion | `completion` | 0 to 100 % | 0 % |
| Start Angle | `start` | any angle | 0° |
| Centre | `center` | a point | 50 %, 50 % of the layer |
| Way | `way` | Clockwise, Counterclockwise, Both Ways | Clockwise |
| Feather | `feather` | 0 to 10000 px | 0 px |

<!-- effects:end -->
