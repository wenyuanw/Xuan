# Xuan 开发指南

[返回首页](../README.md) · [原生 UI 组件](COMPONENTS.md) · [性能实测](../PERFORMANCE.md) · [RAW 解码与样片](RAW.md)

## 构建与打包

在 Windows 11 x64 上安装 rustup，确保可以下载 Rust 组件。打开 PowerShell，在项目根目录执行以下命令。构建脚本只在项目内配置 LLVM 工具，不改全局 PATH。

```powershell
.\build.ps1 -Tests -Package
.\dist\Xuan.exe
```

仓库指定 Rust stable 的 x86_64-pc-windows-gnu 工具链，使用随 Rust 分发的 LLVM 工具和 rust-lld，无需单独安装 Visual Studio。`-Package` 在 `dist` 目录生成包含主程序、解码库、授权说明和快速指南的 ZIP 压缩包。

打包时会校验并提取 [LibRaw 0.22.3 x64](https://www.libraw.org/data/LibRaw-0.22.3-Win64.zip)，也可以把环境变量 `XUAN_LIBRAW_ZIP` 指向已下载的官方归档。仅执行 `cargo build` 不会复制该库。应用运行时不下载解码器或模型。

### 安装版

要制作安装版，先安装 [Inno Setup](https://jrsoftware.org/isdl.php) 6.7.3 或更新的 6.x 版本。如果编译器位于自定义目录，请将环境变量 `XUAN_ISCC` 设为 `ISCC.exe` 的完整路径。

```powershell
.\build.ps1 -Tests -Package -Installer
.\tools\verify-package.ps1
.\tools\test-installer.ps1
```

`-Installer` 在 `dist` 目录生成带版本号的安装程序，可与 `-Package` 同用。安装测试使用独立的应用 ID 和临时目录，验证安装、覆盖更新、快捷方式和卸载。

首页的两个下载按钮和更新说明都指向同一版本。发布新版时，请将 [README](../README.md) 中的三条链接替换为新 Release 的实际地址，并复核下载文件的 SHA-256。

### 工具链

首次直接使用 Cargo 命令前，可运行 `.\build.ps1 -SetupOnly`。构建脚本把本地 LLVM 工具放在 `.cargo\xuan-llvm`，配置写入 `.cargo\config.toml`，两者都由 Git 忽略。由 Cargo 创建的 target 目录可以独立清理。移动项目或切换工具链后，重新运行构建脚本即可更新本地路径。

## 命令行

使用 `--grid` 直接进入网格，可以同时指定多个文件夹。

```powershell
.\dist\Xuan.exe --grid
.\dist\Xuan.exe --grid 'D:\Photos\Roll A' 'D:\Photos\Roll B'
```

## 测试与性能复测

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
.\tools\selection.ps1 -Binary .\dist\Xuan.exe
.\tools\smoke.ps1
.\tools\interaction.ps1 -LegacyProfile
```

将下列命令中的 `D:\Photos` 换成测试相册。测试只读取相册中的文件。

```powershell
cargo run --release --example probe -- 'D:\Photos' 24 --verify
cargo run --release --example probe -- 'D:\Photos' 6 --full
cargo run --release --example probe -- 'D:\Photos' 24 --sensor
cargo run --release --example probe -- 'D:\Photos' 3 --raw
cargo run --release --example analyze -- 'D:\Photos'
$env:XUAN_CHECK_LAYOUTS = '1'
cargo run --release --example preview -- 'D:\Photos' 0
Remove-Item -LiteralPath Env:XUAN_CHECK_LAYOUTS
.\tools\stream.ps1 -Album 'D:\Photos' -Frames 600 -Hz 60 -Compare -Light -Reverse
.\tools\pace.ps1 -Album 'D:\Photos' -Seconds 10
.\tools\pace.ps1 -Album 'D:\Photos' -Seconds 10 -Compare
.\tools\pace.ps1 -Album 'D:\Photos' -Rates 12 -Seconds 60 -Analyze
.\tools\grid.ps1 -Album 'D:\Photos' -Runs 5
```

| 工具 | 检查内容 |
| --- | --- |
| `selection.ps1` | 用合成样片验证回看、评分、排序、筛选、XMP、缓存、分组和手动选片 |
| `smoke.ps1`、`interaction.ps1` | 在独立设置目录运行原生交互测试，包括多文件夹拖放、框选、连翻、网格选择、对照缩放、外观和重启。只有指定 `-CheckRecycle` 才会将测试生成的图片移入回收站 |
| `probe` | 快速预览、全尺寸内嵌图，以及原生与 Windows 的 RAW 解码 |
| [`native_component_gallery`](COMPONENTS.md#运行预览) | 无需相册，检查深浅色及四档缩放，可导出原生组件预览 |
| `preview` | 设置 `XUAN_CHECK_LAYOUTS` 时，在内存中检查深浅色、菜单、网格、文件范围和工具栏的点击区域。至少需要两组照片，四组以上覆盖全部 298 项 |
| `stream.ps1` | 每秒 60 次输入、往返各 600 次。对照测试需要至少 603 组照片 |
| `pace.ps1` | 使用应用内的 `S` 键连翻，记录预览提交间隔。每档 10 秒的测试需至少 123 组照片，前 121 组应可正常显示 |
| `grid.ps1` | 交替测量关闭缓存与重新打开已缓存网格的时间 |

**截图与测试数据**　设置 `XUAN_PREVIEW_GUIDE` 可生成单张、回看、对照和网格截图。`XUAN_PREVIEW_MENUS` 用于检查外观、设置、筛选、整理、选区等菜单。未设置 `XUAN_CHECK_LAYOUTS` 时，`preview` 会将包含相册照片的界面截图写入 `target\preview`。请勿随发布包分发。首页截图仅使用[公开样片](PHOTOS.md)。

`stream`、`pace`、`grid`、`benchmark` 和 `sensor` 在独立的临时 Windows 桌面和设置目录运行，不切换用户桌面。若无法创建桌面对象，脚本会在显示相册前停止。测试条件、计时口径及结果见[性能实测](../PERFORMANCE.md)。

设置 `XUAN_PREVIEW_DUPLICATES` 后运行 `preview`，可用一组含真实副本的测试目录生成检测范围、单组复核、批量处理和确认界面的预览图。测试目录按 `preview <目录一> 0 <目录二> <目录三>` 传入。预览不会修改选片记录。

## 主要模块

Xuan 使用 Rust 直接调用 Win32、Direct2D 和 DirectWrite，界面无需 WebView。

- `catalog`、`metadata`、`decode` 处理照片组、受限范围的 TIFF/EXIF 索引和 [WIC 原生缩放](https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicbitmapsourcetransform-getclosestsize)。
- `sony` 负责受支持 ARW 的传感器解压、边缘感知插值、白平衡和色调映射，原始文件只读。`decode/screen` 管理机内预览的共享读取和慢速磁盘上的读取策略。
- `decode/libraw` 在需要时验证和加载随包的解码库。多品牌样片和限制见 [RAW 兼容性](RAW.md)。
- `loader`、`thumbnails`、`model` 和 `review` 管理按视口调度的解码线程、分级缓存和可撤销的选片状态。
- `analysis` 负责连拍、相似性、清晰度、亮度统计和眼部分析。`task` 在低优先级线程上处理分析、EXIF 索引和 XMP 预检。
- `duplicates` 按整份照片的文件大小分桶，对大于两份的桶使用流式指纹缩小候选集，最后逐字节比较。标记前重新读取原文件。复核状态由 `model/duplicates` 管理，批量变更和撤销共用 `review` 的历史记录。
- `ui` 使用[内部组件](COMPONENTS.md)组合单张、网格、对照和菜单。组件共享 `geometry` 的布局和刻度、`style` 的深浅色以及同一份点击区域。
- `paint` 在 Direct2D 画布上绘制图形和照片，使用 DirectWrite 排版。
- `win` 管理 Win32 消息、DWM 窗口外观和 DPI，`app` 负责输入、动作和按需刷新。
- `store`、`io_worker`、`files` 负责原子保存、串行文件任务、无覆盖复制和 [Windows Shell 回收选项](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags)。
