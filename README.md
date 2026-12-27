<p align="center">
  <img src="docs/images/xuan.png" width="72" height="72" alt="Xuan">
</p>
<h1 align="center">Xuan</h1>

<p align="center">Xuan 是一款基于 Rust 和 Windows 原生技术栈打造的轻量级照片浏览与选片工具，<br>支持高速 RAW 预览、批量选片和多文件夹管理。</p>
<p align="center"><sub>A lightweight, native Windows photo viewer and culling tool built with Rust. Fast RAW previews, minimalist design, zero WebView dependencies.</sub></p>

<p align="center">
  <a href="#开始浏览">快速上手</a> ·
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
      框选多张，批量标记或复制。
    </td>
    <td width="50%" valign="top">
      <a href="docs/images/compare.png"><img src="docs/images/compare.png" width="100%" alt="深色对照视图中并排显示两张海岸灯塔照片，左图固定为参照"></a><br>
      <strong>双图对照</strong> · <kbd>C</kbd><br>
      固定左图，同步放大看细节。
    </td>
  </tr>
</table>

<p align="center"><sub>Xuan 1.3 · Windows 11 x64 · <a href="docs/PHOTOS.md">样片与摄影师</a></sub></p>

## 开始浏览

- **安装版**　双击 `Xuan-Setup-1.3.0-x64.exe`，按提示安装到当前用户的目录。可从开始菜单启动，也可勾选创建桌面快捷方式。卸载会保留照片、标记和设置。
- **便携版**　解压 `Xuan-Windows-x64.zip`，双击 `Xuan.exe` 即可运行。两个版本共用选片记录，建议同一相册只打开一个窗口。

用 `Ctrl + O` 打开照片目录，或把文件夹和照片拖进窗口。直接打开照片会定位到它，并列出同一文件夹里的其他照片。应用记住最近的文件夹列表、当前照片、网格大小、浏览模式和主题。

- **同时浏览多个文件夹**　在系统选择器中按 Ctrl 或 Shift 多选，或一次拖入多个文件夹。左上角带加号的文件夹按钮和 `Ctrl + Shift + O` 可追加其他位置。按住 Ctrl 拖入也可追加。重复目录会合并。点击左上角目录名，能定位或移出文件夹，移出只改变浏览列表。每个文件夹只读取当前层，按打开顺序排列，目录内部按文件名自然排序。
- **单张看图**　左上角保留图标和当前文件夹，顶部可切换单张、对照和网格。用方向键或按住画面两侧箭头连续翻片，也可沿胶片条拖动查找。按 `S` 开始或暂停连翻，用 `Shift + S` 或点击画面上的速度提示切换每秒 3、6、12 张。切换窗口时暂停。
- **网格操作**　按 `G`。单击选中一张，Ctrl 点选多张，Shift 连选，拖动框选，指针靠近上下边缘可继续滚动。缩略图勾选框支持不按键多选。点击缩略图右上角的星号可单独标记这一张。底部浮动工具栏和右键菜单都能加星、标为待删、复制和删除。双击打开大图。Esc 先清空临时选择，切换筛选、退出网格或重启时也会清空。
- **切换范围**　在网格侧栏选择一个文件夹，或点“全部文件夹”合并浏览。全部、星标、待删三种筛选都在当前范围内生效。小窗口可以在网格上方切换筛选。网格会根据照片横竖比例排版，拖动右上角的滑块可调整大小。
- **两张对照**　先在网格里选中两张，按 `C` 并排查看。也可从单张直接按 `C`，首次进入会用相邻照片作参照。左图固定，方向键只翻右图，自动跳过左图。按 `V` 将当前照片设为参照，按 `W` 交换左右。默认同步缩放与平移，按 `Y` 可独立检查焦点。拖动分隔线调整宽度，双击分隔线恢复等宽。按 `0` 让两边适应窗口，再按 `C` 回到右侧照片的单张视图。
- **保留选片结果**　`P` 或空格添加星标，`X` 标为待删，重复按可取消。`U` 清除标记。网格中可一次修改多张，`Ctrl + Z` 整批撤销。每个目录单独保存星标和待删标记。按 `A` 控制标记后自动前进，单张视图中按住 Shift 标记可单次前进。
- **外观**　右上角日月图标提供浅色、深色和跟随系统，按 `L` 直接切换深浅。默认为跟随系统。全屏看图保持黑色背景。主题只改变界面，不改变照片。
- **检查对焦**　适应窗口时，按住鼠标右键在照片上移动，松开还原。双击或 `Z` 切换到 100%，滚轮围绕鼠标缩放，左键拖动平移。

## 文件操作

同一目录里的同名 RAW 与 JPG 显示为一张，按 `J` 切换。不同目录中的同名照片相互独立。只有 ARW 也能直接打开。配对不唯一时会分开显示所有文件。

- **复制**　在网格选中照片后点“复制”。没有临时选择时，`Ctrl + E` 会导出当前文件夹范围内的星标照片。可以复制整组、仅 RAW 或仅 JPG。多目录来源会分子文件夹保存，重名目录加编号。保留原始文件，不转码，不覆盖已有文件。
- **删除**　`X` 仅做标记。网格里先选择，再点“删除”或按 `Delete`。单张和对照视图中 `Delete` 作用于当前照片，对照时为右图。`Ctrl + Delete` 针对当前文件夹范围内的全部待删照片，可能跨目录，也可能包含参照图。请核对照片数、文件数、来源目录数和大小。默认包含同名 RAW 与 JPG，可切换至“仅 RAW”或“仅 JPG”。确认后移入 Windows 回收站。如需恢复，在回收站还原后按 `F5`。
- **查看原文件**　按 `I` 打开信息栏，查看拍摄参数、图像来源和文件大小。点击文件名或按 `Ctrl + R` 在资源管理器中定位。

## 常用快捷键

| 操作 | 快捷键 |
| --- | --- |
| 上一张、下一张 | ←、→ 或鼠标侧键 |
| 连翻、切换连翻速度 | S、Shift + S |
| 进入或退出对照、将当前照片设为参照 | C、V |
| 交换左右、同步或独立缩放 | W、Y |
| 开头、末尾、跨页 | Home、End、Page Up、Page Down |
| 网格、单张 | G，双击网格照片或按 Enter 打开 |
| 网格大小 | Ctrl + 滚轮 |
| 网格全选当前列表、取消选择 | Ctrl + A、Ctrl + D 或 Esc |
| 网格多选、连续选择 | Ctrl + 单击、Shift + 单击或 Shift + 方向键 |
| 打开和追加文件夹 | Ctrl + O、Ctrl + Shift + O |
| 浅色与深色切换 | L |
| 星标、待删、清除标记 | P 或空格、X、U |
| 撤销标记 | Ctrl + Z |
| 自动前进 | A |
| 全部、星标、待删 | Ctrl + 1、Ctrl + 2、Ctrl + 3 |
| 恢复适应窗口、切换 100% | 0、Z 或双击 |
| 缩放、滚动胶片条 | 滚轮、在胶片条上滚动 |
| 直接翻页 | Shift + 滚轮 |
| 同名 RAW 和 JPG 切换 | J |
| 查看当前 ARW 传感器图像 / 返回 | R |
| 使用 Windows RAW 解码 | Shift + R |
| 照片信息、胶片条、全屏 | I、T、F 或 F11 |
| 撤回一级、关闭确认框 | Esc |
| 复制所选或导出星标、刷新 | Ctrl + E、F5 |
| 删除当前或所选、清理待删 | Delete、Ctrl + Delete |
| 快捷键帮助 | ? 或 F1 |

### 命令行

```powershell
.\dist\Xuan.exe --grid
.\dist\Xuan.exe --grid 'D:\Photos\Roll A' 'D:\Photos\Roll B'
```

## 照片和数据

- Sony α6700（ILCE-6700）的 ARW 默认读取机内 JPEG 预览。快速浏览使用 1616×1080，停留时根据屏幕尺寸提高清晰度，放大后可使用 6192×4128 预览。尺寸和是否提供预览由相机决定。
- `R` 查看传感器数据。对 ILCE-6700 全尺寸、14 位无损压缩 ARW，Xuan 在 Rust 中逐块解压，读取机内白平衡并进行去马赛克，输出 6240 × 4168 的 sRGB 预览。机内小图仅用于估计整体曝光。RAW 预览的色调、锐度和可见边缘会与相机 JPEG 有差异。
- 其他 ARW 布局会尝试 Windows RAW 图像扩展。`Shift + R` 可直接调用系统解码进行对照。再次按 `R` 或换一张回到机内预览。仅使用机内预览或上述原生解码路径时无需该扩展。
- 遇到带有 MPF 全高清缩略图的 JPEG，高速翻片时优先用它，放大后从 JPEG 主图加载细节。
- DNG 优先使用可读的内嵌 JPEG，清晰度受预览尺寸限制。JPEG、PNG、TIFF、BMP、WebP 和 HEIF 等由本机可用的 WIC 编解码器处理。此工具以选片为主，没有 RAW 参数编辑或相机配置文件管理功能。
- 读取 EXIF 方位。标为 Adobe RGB 的相机预览通过查找表转换到 sRGB。没有做显示器级 ICC 校准。
- 设置和选片记录存放在 `%LOCALAPPDATA%\Xuan\PhotoBrowser`。从 1.1 升级时继续使用原有的 `%LOCALAPPDATA%\Luma\PhotoBrowser`，照片旁不生成附属文件。缓存只存内存。标记通过文件名、大小和修改时间匹配，避免把旧的待删标记套用到替换文件上。建议同一目录只开一个选片窗口。
- 删除前会检查文件是否变化，使用 Windows Shell 的回收操作，拒绝永久删除回退。只允许从本地固定磁盘回收。存储卡、网络盘请先复制到本地。Ctrl + Z 只撤销标记，无法代替回收站还原。

## 性能实测

[查看各版实机对照、测试口径和复测命令](PERFORMANCE.md)。测试覆盖启动首图、每秒 30 / 60 次双向翻片、整目录遍历、跨页、放大、传感器解码与内存占用。

在 Sony α6700 实测相册上，按 `S` 以每秒 12 张自动连翻一分钟，720 张全部按顺序提交。预览提交间隔中位数为 83.34 毫秒，P95 为 84.12 毫秒。这个数字记录 Direct2D 提交，不包含屏幕刷新。不同硬盘和系统负载下的结果会有波动。

连续翻片会按方向预读，停留后自动增加细节。按 R 后立即换片会取消已离开画面的原生 RAW 解码。遇到读盘较慢的情况，程序会短暂调整本地 ARW 的读取方式。

## 从源码构建

使用 PowerShell，在项目根目录运行以下命令。需要 rustup 和可下载 Rust 组件的网络环境。构建脚本只在项目内配置 LLVM 工具，不改全局 PATH。

```powershell
.\build.ps1 -Tests -Package
.\dist\Xuan.exe
```

仓库指定 Rust stable 的 x86_64-pc-windows-gnu 工具链，使用随 Rust 分发的 LLVM 工具和 rust-lld，无需单独安装 Visual Studio。`-Package` 在 `dist` 目录生成仅含程序和中文快速指南的 ZIP 压缩包。

要制作安装版，先安装 [Inno Setup](https://jrsoftware.org/isdl.php) 6.7.3 或更新的 6.x 版本。如果编译器位于自定义目录，请将环境变量 `XUAN_ISCC` 设为 `ISCC.exe` 的完整路径。

```powershell
.\build.ps1 -Installer
.\tools\test-installer.ps1
```

`-Installer` 在 `dist` 目录生成带版本号的安装程序，可与 `-Package` 同用。第二条命令使用独立的应用 ID 和临时目录，验证安装、覆盖更新、快捷方式和卸载。

首次直接使用 Cargo 命令前，可运行 `.\build.ps1 -SetupOnly`。构建脚本把本地 LLVM 工具放在 `.cargo\xuan-llvm`，配置写入 `.cargo\config.toml`，两者都由 Git 忽略。由 Cargo 创建的 target 目录可以独立清理。移动项目或切换工具链后，重新运行构建脚本即可更新本地路径。

<details>
<summary>测试与性能复测</summary>

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
.\tools\verify-package.ps1
.\tools\smoke.ps1
.\tools\interaction.ps1 -LegacyProfile

# 将路径替换成待测相册。以下命令仅从相册读取。
cargo run --release --example probe -- 'D:\Photos' 24 --verify
cargo run --release --example probe -- 'D:\Photos' 6 --full
cargo run --release --example probe -- 'D:\Photos' 24 --sensor
cargo run --release --example probe -- 'D:\Photos' 3 --raw
$env:XUAN_CHECK_LAYOUTS = '1'
cargo run --release --example preview -- 'D:\Photos' 0
Remove-Item Env:XUAN_CHECK_LAYOUTS
.\tools\stream.ps1 -Album 'D:\Photos' -Frames 600 -Hz 60 -Compare -Light -Reverse
.\tools\pace.ps1 -Album 'D:\Photos' -Seconds 10
.\tools\pace.ps1 -Album 'D:\Photos' -Seconds 10 -Compare
```

`probe` 可验证快速预览和全尺寸内嵌图，或抽测原生与 Windows 的 RAW 解码。设置 `XUAN_CHECK_LAYOUTS` 后，`preview` 只在内存中检查 102 种布局的按钮位置，至少需要两组照片。未设置时会在 `target\preview` 下生成含真实照片的本地界面截图，请勿随发布包分发。上面的方向键对照测速需要至少 603 组照片。`pace.ps1` 按 `S` 启动应用内的三档自动连翻，记录各张预览之间的实际提交间隔。每档 10 秒的测试至少需要 123 组照片，开头 121 组应可正常显示。可加 `-Rates 12 -Seconds 60` 单独测最快一档。`smoke.ps1` 使用生成的测试素材和独立的设置目录。`interaction.ps1` 额外检查多文件夹拖放、框选、连翻、网格选择、双图同步与独立缩放、外观和重启。只有显式使用 `-CheckRecycle` 时，两种窗口测试才会将自行生成的测试图放进 Windows 回收站。

对真实相册执行的窗口测速脚本（`stream`、`pace`、`benchmark`、`sensor`）使用独立的临时 Windows 桌面和设置目录，不切换用户桌面。若当前环境禁止创建桌面对象，脚本会在显示相册前停止。

</details>

### 实现

Xuan 使用 Rust 直接调用 Win32、Direct2D 和 DirectWrite，界面无需 WebView。

- `catalog`、`metadata`、`decode` 处理照片组、受限范围的 TIFF/EXIF 索引和 [WIC 原生缩放](https://learn.microsoft.com/en-us/windows/win32/api/wincodec/nf-wincodec-iwicbitmapsourcetransform-getclosestsize)。
- `sony` 负责受支持 ARW 的传感器解压、边缘感知插值、白平衡和色调映射，原始文件只读。`decode/screen` 管理机内预览的共享读取和慢速磁盘上的读取策略。
- `loader`、`model`、`review` 管理按可见区域调度的解码线程、分级缓存和可撤销的选片状态。
- `win`、`app`、`geometry`、`paint`、`ui` 负责原生消息、窗口缩放、Direct2D 绘制和输入响应。
- `store`、`io_worker`、`files` 负责原子保存、串行文件任务、无覆盖复制和 [Windows Shell 回收选项](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-setoperationflags)。
