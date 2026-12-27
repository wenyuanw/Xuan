<p align="center">
  <img src="docs/images/xuan.png" width="72" height="72" alt="Xuan">
</p>
<h1 align="center">Xuan</h1>

<p align="center">Xuan 是一款基于 Rust 和 Windows 原生技术栈打造的轻量级照片浏览与选片工具，<br>支持高速 RAW 预览、批量选片和多文件夹管理。</p>
<p align="center"><sub>A lightweight, native Windows photo viewer and culling tool built with Rust. Fast RAW previews, minimalist design, zero WebView dependencies.</sub></p>

<p align="center">
  <a href="#开始浏览">快速上手</a> ·
  <a href="#本机辅助选片">辅助选片</a> ·
  <a href="docs/RAW.md">RAW 兼容性</a> ·
  <a href="#常用快捷键">快捷键</a> ·
  <a href="#性能实测">性能实测</a> ·
  <a href="#从源码构建">构建与打包</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/viewer-dark.png">
    <img src="docs/images/viewer-light.png" width="100%" alt="Xuan 单张视图，山峰在云间被晚霞照亮，底部胶片条显示前后照片">
  </picture>
  <br>
  <kbd>S</kbd> 连翻 · <kbd>Shift</kbd> + <kbd>S</kbd> 切换每秒 3、6、12 张
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/images/grid.png"><img src="docs/images/grid.png" width="100%" alt="浅色网格中已选 4 张风景样片，底部显示批量操作栏"></a><br>
      <strong>网格选片</strong> · <kbd>G</kbd><br>
      批量评分、标记、复制或删除。
    </td>
    <td width="50%" valign="top">
      <a href="docs/images/compare.png"><img src="docs/images/compare.png" width="100%" alt="深色对照视图中并排显示两张海岸灯塔照片，左图固定为参照"></a><br>
      <strong>双图对照</strong> · <kbd>C</kbd><br>
      固定左图，同步放大看细节。
    </td>
  </tr>
</table>

<p align="center"><sub>Xuan 2.0 · Windows 11 x64 · <a href="docs/PHOTOS.md">样片与摄影师</a></sub></p>

## 开始浏览

Windows 11 x64 上可以使用安装版或便携版。两者共用本机选片记录，建议同一目录只开一个选片窗口。

- **安装版**　运行 `Xuan-Setup-2.0.0-x64.exe`，按提示安装到当前用户目录。可以创建桌面快捷方式，卸载保留照片、标记和设置。
- **便携版**　完整解压 `Xuan-Windows-x64.zip`，双击 `Xuan.exe`。请保留同目录的 `Xuan.LibRaw.dll`、解码库说明和中文快速指南。

### 快速选片

1. **打开相册**　按 `Ctrl + O` 多选文件夹，也可以直接拖入文件夹或照片。用 `Ctrl + Shift + O` 追加其他目录。点击左上角目录名可定位或移出目录。每个目录只读取当前层，移出不影响磁盘文件。
2. **高速浏览**　按方向键或鼠标侧键翻片，也可以按住两侧箭头或拖动胶片条。`S` 开始或暂停自动连翻，`Shift + S` 切换每秒 3、6、12 张。慢盘上若下一张尚未就绪，会先停留在当前照片。
3. **回看刚才的画面**　暂停后会短暂显示最近看过的 6 张预览，点击即可跳回。连翻时按住 `Backspace` 每秒倒放 4 张，松开继续向前。切到其他窗口会暂停。
4. **批量选片**　按 `G` 进入网格。用 Ctrl 加选、Shift 连选，或直接拖动框选。勾选框、右键菜单和底部浮动栏支持鼠标批量操作。双击打开大图，`Esc` 清空临时选择。
5. **区分标记和评分**　按 `P` 或空格保留，`X` 标为待删，`U` 清除标记。按 `1` 到 `5` 评分，`Shift + 0` 清除星级。两者互相独立。`Ctrl + Z` 撤销整批修改。网格侧栏显示本轮进度，已有标记或星级的照片都算已处理。
6. **缩小范围**　用 `Ctrl + 4` 继续挑既未标记也未评分的照片，`Ctrl + 1` 返回当前目录范围的全部照片。`O` 可按名称、拍摄时间、修改时间、大小、星级或文件夹排序，也可设最低星级。`D` 按相机、镜头、焦距、光圈、快门、ISO、日期和格式组合筛选。应用拍摄参数会替换之前的筛选。

<details>
<summary>看一下暂停后的回看条</summary>

[![暂停自动连翻后，六张最近看过的预览悬浮在照片下方](docs/images/recall.png)](docs/images/recall.png)

</details>

### 对照与检查焦点

在网格选两张，按 `C` 并排查看。从单张直接进入时，首次使用相邻照片作为参照。左图固定，方向键只翻右图。按 `V` 固定当前图，`W` 交换左右，`Y` 切换同步和独立缩放。拖动分隔线调整宽度，双击分隔线恢复等宽。

适应窗口时，按住右键移动检查焦点，松开还原。双击照片或按 `Z` 切换 100%，滚轮缩放，左键拖动平移。`0` 恢复适应窗口。`L` 切换浅色与深色，外观菜单可选跟随系统。全屏看图保持黑色背景。

## 本机辅助选片

**按 `B` 打开面板，按 `Enter` 开始。** Xuan 仅在用户启动时分析已打开的相册。按 `Esc` 关闭面板后，后台分析会继续，翻片时自动让行。再次按 `B` 可查看进度，分析时按空格暂停或继续。

| 想做什么 | 操作 |
| --- | --- |
| 从一组里挑出一张 | 在结果面板按 `1` 看连拍、`2` 看相似组。双击封面展开，`C` 把推荐图固定在左侧，方向键切换右图 |
| 确认组内选择 | 展开组后按 `K` 保留当前图，对照时 `Shift + K` 保留左图。组内其余**未标记且未评分**的照片设为待删。可以整组撤销 |
| 优先检查可能有问题的照片 | `3` 组内推荐、`4` 疑似模糊、`5` 暗部偏多、`6` 高光偏多、`7` 相同预览、`8` 疑似闭眼 |
| 复核细节 | 分析完成后，`I` 查看清晰度、预览直方图和明暗占比。有可用眼部位置时，`E` 放大检查，再按还原 |
| 退出结果 | `Backspace` 返回上一级。结果面板内 `0` 回到全部，`R` 清除本次分析，保留标记和评分 |

分析**不会自动标记、移走或删除照片**。只有手动执行的选片操作才改变记录，清理待删仍需另行确认。结果只在本次相册中保留，刷新或重新打开后需要重新分析。

<details>
<summary>分析依据和限制</summary>

- 连拍按同一文件夹、相机型号和相邻拍摄时间分组。双方都有亚秒时间时，间隔阈值为 750 毫秒，否则为 1 秒。相似组按预览的结构和颜色比较，支持跨目录查找。
- 清晰度来自预览中的局部边缘。曝光指标来自预览亮度分布。低纹理、逆光、剪影和刻意虚化可能被误判。预览相同不等于原始文件逐字节相同。
- 开始前可在面板按 `E` 关闭眼部分析。启用时由 Windows ML 在本机 CPU 上运行 [YuNet 和 MediaPipe 模型](assets/models/README.md)。不上传照片、不识别身份、不保存人脸关键点。模型不可用时，其他分析仍可运行。
- 小脸、侧脸、遮挡或反光可能导致眼部无法评估或判断有误。没有闭眼提示也需要自行复核。缺少可用预览的文件可能被跳过，后台不会为了补齐统计而强制执行完整 RAW 解码。

</details>

## 文件操作

唯一同名的 RAW 和 JPG 在同一文件夹内合并显示，按 `J` 切换。配对不唯一时分开列出。不同目录中的同名照片互相独立。点击文件名或按 `Ctrl + R` 在资源管理器中定位。

- **复制**　`Ctrl + E` 复制网格所选原文件。没有临时选择时，导出当前列表中的保留项。可以选整组、仅 RAW 或仅 JPG。多目录来源分子目录保存，不转码、不覆盖已有文件。
- **删除**　按 `X` 只做标记。`Delete` 在网格里处理所选，在单张或对照里处理当前图，对照时为右图。`Ctrl + Delete` 清理当前列表中的待删照片，可能涉及多个目录或参照图。折叠组中只处理可见的封面。确认前请核对范围、文件数和大小，默认包含同名 RAW 与 JPG。
- **恢复**　只支持本地固定磁盘的 Windows 回收站，无法回收时拒绝永久删除。恢复时请在回收站中还原，再按 `F5`。应用内 `Ctrl + Z` 用于撤销标记、评分或导入。
- **同步 XMP**　按 `M` 先检查差异。网格有临时选择时只处理所选，否则处理当前列表。选择导入或写入后，需再次确认。同名配对共用一份 `.xmp`。复制和移入回收站只处理照片文件。

<details>
<summary>XMP 互通与备份</summary>

按 [Adobe XMP 基本命名空间](https://developer.adobe.com/xmp/docs/xmp-namespaces/xmp/) 读写 `xmp:Rating`，待删写为 `-1`，未评分为 `0`，其余为 `1` 到 `5`。独立的保留、待删和原星级同时存入 `xuan:Decision` 和 `xuan:Stars`。第三方软件可能只读取标准评分。

只导出有标记或星级的照片。清空本地记录不会抹掉已有旁车。更新前再次检查文件，原旁车备份为同目录的 `.xmp.xuan-*.bak`。解析失败、文件冲突、超出大小限制或已有内容发生变化时会跳过写入。导入可撤销，已写入的文件需用备份恢复。原照片不写入元数据。

</details>

## 常用快捷键

| 操作 | 快捷键 |
| --- | --- |
| 上一张、下一张 | ←、→ 或鼠标侧键 |
| 连翻、切换速度、倒放 | S、Shift + S、连翻时按住 Backspace |
| 进入或退出对照、将当前照片设为参照 | C、V |
| 交换左右、同步或独立缩放 | W、Y |
| 开头、末尾、跨页 | Home、End、Page Up、Page Down |
| 网格、单张 | G，双击网格照片或按 Enter 打开 |
| 网格大小 | Ctrl + 滚轮 |
| 网格全选当前列表、取消选择 | Ctrl + A、Ctrl + D 或 Esc |
| 网格多选、连续选择 | Ctrl + 单击、Shift + 单击或 Shift + 方向键 |
| 打开和追加文件夹 | Ctrl + O、Ctrl + Shift + O |
| 浅色与深色切换 | L |
| 保留、待删、清除标记 | P 或空格、X、U |
| 评分、清除评分 | 1 至 5、Shift + 0 |
| 撤销整批标记、评分或 XMP 导入 | Ctrl + Z |
| 自动前进 | A |
| 全部、保留、待删、未标记 | Ctrl + 1、2、3、4 |
| 排序与最低星级、拍摄参数 | O、D |
| 辅助选片、眼部放大 | B、E |
| 展开组后选定当前图、选定对照左图 | K、Shift + K |
| 同步 XMP 旁车 | M |
| 恢复适应窗口、切换 100% | 0、Z 或双击 |
| 缩放、滚动胶片条 | 滚轮、在胶片条上滚动 |
| 直接翻页 | Shift + 滚轮 |
| 同名 RAW 和 JPG 切换 | J |
| 查看当前 RAW 传感器图像 / 返回 | R |
| 使用 Windows RAW 解码 | Shift + R |
| 照片信息、胶片条、全屏 | I、T、F 或 F11 |
| 退出当前模式、关闭确认框 | Esc |
| 复制所选或导出保留、刷新 | Ctrl + E、F5 |
| 删除当前或所选、清理待删 | Delete、Ctrl + Delete |
| 快捷键帮助 | ? 或 F1 |

### 命令行

```powershell
.\dist\Xuan.exe --grid
.\dist\Xuan.exe --grid 'D:\Photos\Roll A' 'D:\Photos\Roll B'
```

## 照片和数据

- **RAW**　支持 Sony ARW、Canon CR2 / CR3、Nikon NEF / NRW、Fujifilm RAF、Panasonic RW2、Olympus ORF、Pentax PEF 和 DNG。优先读取机内 JPEG，无需另存同名 JPG。按 `R` 请求传感器图像，`Shift + R` 可尝试系统解码。机型、压缩方式和预览尺寸会影响结果。[查看测试机型及解码路径](docs/RAW.md)
- **常用格式**　JPEG、PNG、TIFF、BMP、WebP、HEIF 和 HEIC 由本机可用的 WIC 编解码器处理。识别 EXIF 方位，标记为 Adobe RGB 的机内预览会转换到 sRGB。未做显示器级 ICC 校准。
- **设置与标记**　存放在 `%LOCALAPPDATA%\Xuan\PhotoBrowser`。如果新目录尚未创建，旧版用户会继续使用原有 `%LOCALAPPDATA%\Luma\PhotoBrowser`。按文件名、大小和修改时间匹配照片，避免把旧标记套到替换文件上。
- **缩略图**　网格默认在本机缓存小图，目标上限 512 MiB。外观菜单可以关闭或清理。单张、对照和连翻不依赖这个磁盘缓存。相册旁只在主动确认写入 XMP 时产生旁车文件。

## 性能实测

在 i5-9400F、32 GB 内存和 RTX 2060 SUPER 的 Windows 11 电脑上，使用 SATA 机械硬盘中的 2,136 个 Sony 相册条目测试 2.0.0 交付版。

- 按 `S` 以每秒 12 张连翻一分钟，正常浏览与已启动本机分析两轮都按序提交 **720 / 720** 张预览。提交间隔 P95 分别为 84.06 和 84.05 毫秒。
- 每秒约 60 次方向键输入，向前和返回各 600 次。正常浏览的输入到 Direct2D 提交 P95 分别为 2.49 和 2.43 毫秒。
- 在 5 轮新进程测试中，从点击网格到可见缩略图就绪的中位耗时，关闭磁盘缓存为 61.25 毫秒，重新打开已缓存的网格为 **46.40 毫秒**。

连翻和按键计时截至 Direct2D 提交，未计入桌面合成和显示器刷新。不同设备、文件和系统负载会影响结果。

[对比 1.3 和 2.0，查看慢速解码、网格缓存及复测命令](PERFORMANCE.md)

## 从源码构建

使用 PowerShell，在项目根目录运行以下命令。需要 rustup 和可下载 Rust 组件的网络环境。构建脚本只在项目内配置 LLVM 工具，不改全局 PATH。

```powershell
.\build.ps1 -Tests -Package
.\dist\Xuan.exe
```

仓库指定 Rust stable 的 x86_64-pc-windows-gnu 工具链，使用随 Rust 分发的 LLVM 工具和 rust-lld，无需单独安装 Visual Studio。`-Package` 在 `dist` 目录生成包含主程序、解码库、授权说明和快速指南的 ZIP 压缩包。

打包时会校验并提取 [LibRaw 0.22.3 x64](https://www.libraw.org/data/LibRaw-0.22.3-Win64.zip)，也可以把环境变量 `XUAN_LIBRAW_ZIP` 指向已下载的官方归档。仅执行 `cargo build` 不会复制该库。应用运行时不下载解码器或模型。

要制作安装版，先安装 [Inno Setup](https://jrsoftware.org/isdl.php) 6.7.3 或更新的 6.x 版本。如果编译器位于自定义目录，请将环境变量 `XUAN_ISCC` 设为 `ISCC.exe` 的完整路径。

```powershell
.\build.ps1 -Tests -Package -Installer
.\tools\verify-package.ps1
.\tools\test-installer.ps1
```

`-Installer` 在 `dist` 目录生成带版本号的安装程序，可与 `-Package` 同用。安装测试使用独立的应用 ID 和临时目录，验证安装、覆盖更新、快捷方式和卸载。

首次直接使用 Cargo 命令前，可运行 `.\build.ps1 -SetupOnly`。构建脚本把本地 LLVM 工具放在 `.cargo\xuan-llvm`，配置写入 `.cargo\config.toml`，两者都由 Git 忽略。由 Cargo 创建的 target 目录可以独立清理。移动项目或切换工具链后，重新运行构建脚本即可更新本地路径。

<details>
<summary>测试与性能复测</summary>

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
.\tools\selection.ps1 -Binary .\dist\Xuan.exe
.\tools\smoke.ps1
.\tools\interaction.ps1 -LegacyProfile

# 将路径替换成待测相册。以下命令仅从相册读取。
cargo run --release --example probe -- 'D:\Photos' 24 --verify
cargo run --release --example probe -- 'D:\Photos' 6 --full
cargo run --release --example probe -- 'D:\Photos' 24 --sensor
cargo run --release --example probe -- 'D:\Photos' 3 --raw
cargo run --release --example analyze -- 'D:\Photos'
$env:XUAN_CHECK_LAYOUTS = '1'
cargo run --release --example preview -- 'D:\Photos' 0
Remove-Item Env:XUAN_CHECK_LAYOUTS
.\tools\stream.ps1 -Album 'D:\Photos' -Frames 600 -Hz 60 -Compare -Light -Reverse
.\tools\pace.ps1 -Album 'D:\Photos' -Seconds 10
.\tools\pace.ps1 -Album 'D:\Photos' -Seconds 10 -Compare
.\tools\pace.ps1 -Album 'D:\Photos' -Rates 12 -Seconds 60 -Analyze
.\tools\grid.ps1 -Album 'D:\Photos' -Runs 5
```

`probe` 可验证快速预览和全尺寸内嵌图，或抽测原生与 Windows 的 RAW 解码。设置 `XUAN_CHECK_LAYOUTS` 后，`preview` 只在内存中检查 222 种布局的按钮位置，至少需要两组照片。未设置时会在 `target\preview` 下生成含真实照片的本地界面截图，请勿随发布包分发。上面的方向键对照测速需要至少 603 组照片。`pace.ps1` 按 `S` 启动应用内的三档自动连翻，记录各张预览之间的实际提交间隔。每档 10 秒的测试至少需要 123 组照片，开头 121 组应可正常显示。可加 `-Rates 12 -Seconds 60` 单独测最快一档。`selection.ps1` 在合成样片上覆盖回看、评分、排序、筛选、XMP、缓存、分组和手动选片。`smoke.ps1` 使用生成的测试素材和独立的设置目录。`interaction.ps1` 额外检查多文件夹拖放、框选、连翻、网格选择、双图同步与独立缩放、外观和重启。只有显式使用 `-CheckRecycle` 时，`smoke.ps1` 或 `interaction.ps1` 才会将自行生成的测试图放进 Windows 回收站。

对真实相册执行的窗口测速脚本（`stream`、`pace`、`grid`、`benchmark`、`sensor`）使用独立的临时 Windows 桌面和设置目录，不切换用户桌面。若当前环境禁止创建桌面对象，脚本会在显示相册前停止。

</details>

### 实现

Xuan 使用 Rust 直接调用 Win32、Direct2D 和 DirectWrite，界面无需 WebView。

- `catalog`、`metadata`、`decode` 处理照片组、受限范围的 TIFF/EXIF 索引和 [WIC 原生缩放](https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicbitmapsourcetransform-getclosestsize)。
- `sony` 负责受支持 ARW 的传感器解压、边缘感知插值、白平衡和色调映射，原始文件只读。`decode/screen` 管理机内预览的共享读取和慢速磁盘上的读取策略。
- `decode/libraw` 在需要时验证和加载随包的解码库。多品牌样片和限制见 [RAW 兼容性](docs/RAW.md)。
- `loader`、`thumbnails`、`model` 和 `review` 管理按视口调度的解码线程、分级缓存和可撤销的选片状态。
- `analysis` 负责连拍、相似性、清晰度、亮度统计和眼部分析。`task` 在低优先级线程上处理分析、EXIF 索引和 XMP 预检。
- `win`、`app`、`geometry`、`paint`、`ui` 负责原生消息、窗口缩放、Direct2D 绘制和输入响应。
- `store`、`io_worker`、`files` 负责原子保存、串行文件任务、无覆盖复制和 [Windows Shell 回收选项](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags)。
