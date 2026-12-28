# Xuan 原生 UI 组件

[开发指南](DEVELOPMENT.md) · [组件源码](../src/ui/components/) · [浅色预览](images/components-light.png) · [深色预览](images/components-dark.png)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/components-dark.png">
  <img src="images/components-light.png" alt="Xuan 按钮、图标、菜单、开关、滑杆、进度条、确认框、分段切换和照片选择卡片" width="1000">
</picture>

这张图由应用实际使用的组件离屏绘制。预览只参与测试，不需要相册。

## 统一的视觉规则

颜色和尺寸集中在 [style.rs](../src/style.rs)。下表的尺寸均为逻辑像素。

| 场景 | 规则 |
| --- | --- |
| 操作按钮 | 每组突出一个橙色主操作。取消和返回用中性次按钮，确认删除用红色。禁用按钮保留轮廓范围，跳过鼠标和键盘操作。 |
| 工具和选择 | 已打开的工具和偏好设置使用橙色。相册内容的选中项、勾选框和对照使用绿色。保留与待删标记各自沿用橙色和红色。 |
| 鼠标与键盘 | 悬停与按下时保持选中底色，键盘焦点使用独立描边。分段切换使用 `Ui::tabs`，相邻按钮留 4 像素间距，点击区域连续。 |
| 标题和圆角 | 按钮文字 13，菜单标题 14，对话框标题 18。控件、卡片、浮层和对话框的圆角依次为 6、8、12、14。 |
| 对话框 | 使用 `Dialog::heading` 和 `Dialog::action` 对齐左右边缘，内边距 24。底部按钮高 36，用 `Dialog::before` 保持 10 像素间距。 |
| 照片上的标记 | 缩略图的文字徽标使用固定深色底和浅色字，避免随主题变化降低在照片上的可读性。 |

## 从一个按钮开始

视图在每帧用逻辑像素排版，通过 `Ui::show` 把矩形、动作和控件放在一起。下面的代码可以放在 `src/ui` 下的 `impl Ui<'_>` 中。

```rust
fn folder_tools(&mut self, bounds: Rect) {
    let mut row = Row::new(bounds, 8.);
    self.show(row.take(116.), Action::Open, Button::primary("打开文件夹"));
    self.show(
        row.take(36.),
        Action::Settings,
        IconButton::new(Icon::Settings, 18.).selected(self.m.modal == Modal::Settings),
    );
}
```

`show` 根据输入确定 `Idle`、`Hovered`、`Pressed` 或 `Disabled`，再登记点击区域并绘制。传入 `Action::None` 会显示禁用状态，鼠标和菜单键盘导航都会跳过该控件。可用 `Component::hit_rect` 扩大点击范围，例如让滑杆两端更容易拖到。

## 选用组件

| 需求 | 组件 | 已有用法 |
| --- | --- | --- |
| 按钮、图标、带自定义内容的按钮 | [Button、IconButton、ButtonFace](../src/ui/components/button.rs) | [顶栏](../src/ui/chrome.rs) |
| 分段切换 | [Tab、TabContent](../src/ui/components/tabs.rs) | [浏览模式](../src/ui/chrome.rs) · [重复照片](../src/ui/duplicates.rs) · [筛选与排序](../src/ui/filters.rs) · [文件范围](../src/ui/dialog.rs) |
| 卡片和勾选框 | [Card、CheckBox](../src/ui/components/controls.rs) | [网格选择](../src/ui/sheet.rs) · [拍摄参数](../src/ui/facets.rs) · [检测范围](../src/ui/duplicates.rs) · [外观](../src/ui/settings.rs) |
| 弹出菜单、命令和快捷键 | [Popover、MenuItem](../src/ui/components/menu.rs) · [Menu](../src/ui/hits.rs) | [文件夹](../src/ui/menus.rs) · [整理](../src/ui/filters.rs) |
| 模态确认、悬停说明、操作反馈 | [Dialog、Tooltip、Toast](../src/ui/components/overlay.rs) | [回收站确认](../src/ui/dialog.rs) · [视图入口](../src/ui/mod.rs) |
| 开关、数值和进度 | [Switch、Slider、ProgressBar](../src/ui/components/controls.rs) | [设置](../src/ui/settings.rs) · [缩略图尺寸](../src/ui/sheet.rs) · [本机分析](../src/ui/assist.rs) |
| 横排、纵排、角落叠放 | [Row、Column、Stack](../src/ui/components/layout.rs) | [网格缩略图](../src/ui/gallery.rs) · [外观卡片](../src/ui/settings.rs) |
| 外观和颜色 | [Theme](../src/store.rs) · [Palette](../src/style.rs) | [Direct2D 画布](../src/paint.rs) |
| 随时间变化的数值 | [Animation](../src/ui/components/animation.rs) | [网格与胶片条滚动](../src/app/scroll.rs) |

## 输入、绘制与性能

- **动作由应用执行。** [Win32 窗口](../src/win.rs)接收消息，[输入处理](../src/app/input.rs)把鼠标和键盘输入转换为动作。[应用](../src/app.rs)处理选片、解码请求和文件操作。组件只接收绘制所需的数据，使用 [Canvas](../src/paint.rs) 调用 Direct2D 和 DirectWrite。
- **每帧只维护一份点击区域。** [draw_into](../src/ui/mod.rs) 复用 `HitMap` 的存储。后绘制的控件先接收点击。弹出菜单使用 `self.popover(...)` 定位并隔开背景，空白处不会触发下层操作。键盘复核动作和位置，避免异步刷新后误触其他命令。提交绘制失败时清空点击区域。
- **绘制与拖动共用数值范围。** [Scale](../src/geometry/scale.rs) 的 `position` 把值映射到坐标，`value_at` 做反向转换。画滑杆和响应拖动时使用相同的区间及轨道矩形。DPI 转换留给窗口和画布。
- **颜色按用途命名。** 主题偏好有跟随系统、浅色和深色三种。全屏看图使用深色。控件传入 `INK`、`JADE`、`DANGER` 等颜色，由画布解析一次。照片位图保留原色。颜色使用 RGB 或Alpha 非零的 ARGB，`ButtonFace` 的填充值为零时跳过背景。
- **滚动按需刷新。** 滚轮先响应一部分位移，余下距离在 96 毫秒内按实际经过的时间缓出。结束或被打断时停用计时器。Windows 关闭动画效果时直接定位。这一过渡只用于网格和胶片条，单张翻片和自动连翻各自独立。

## 运行预览

在已完成[构建配置](DEVELOPMENT.md#工具链)的 Windows 环境中，从项目根目录执行以下命令。

```powershell
$previous = $env:XUAN_COMPONENT_PREVIEW
try {
    $env:XUAN_COMPONENT_PREVIEW = '1'
    cargo test --locked --lib native_component_gallery
} finally {
    $env:XUAN_COMPONENT_PREVIEW = $previous
}
```

检查 `target\component-preview\light.png` 和 `dark.png`。常规测试会在 100%、125%、150%、200% 缩放下验证两套颜色，仅设置上述变量时才会导出 100% 的 PNG。另有独立测试检查可用文字按钮在默认、悬停和按下状态下的对比度。字体光栅化随设备而变，像素断言只采样纯色区域。

新增组件时，在 [components/mod.rs](../src/ui/components/mod.rs) 内部导出类型，在[预览](../src/ui/components/preview.rs)中补充典型状态，再运行[布局与原生交互检查](DEVELOPMENT.md#测试与性能复测)。
