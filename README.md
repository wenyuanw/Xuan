<p align="center">
  <img src="docs/images/xuan.png" width="64" height="64" alt="Xuan">
</p>
<h1 align="center">Xuan</h1>

<p align="center">Xuan 是一款基于 Rust 和 Windows 原生技术栈打造的轻量级照片浏览与选片工具，<br>支持高速 RAW 预览、批量选片和多文件夹管理。</p>

<p align="center">
  <a href="https://github.com/wenyuanw/Xuan/releases/download/v2.0.0/Xuan-Setup-2.0.0-x64.exe"><img src="docs/images/download-setup.svg" width="144" height="40" alt="下载安装版（EXE）"></a>&nbsp;
  <a href="https://github.com/wenyuanw/Xuan/releases/download/v2.0.0/Xuan-Windows-x64.zip"><img src="docs/images/download-portable.svg" width="144" height="40" alt="下载便携版（ZIP）"></a>
  <br>
  <sub>Windows 11 x64　·　<a href="https://github.com/wenyuanw/Xuan/releases/tag/v2.0.0">v2.0.0 更新说明与校验值</a>　·　界面预览与使用指南对应开发版 2.1.0</sub>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/viewer-dark.png">
    <img src="docs/images/viewer-light.png" width="100%" alt="Xuan 单张视图，山峰在云间被晚霞照亮，底部胶片条显示前后照片">
  </picture>
  <br>
  <kbd>S</kbd> 连翻 · 点击速度切换每秒 3、6、12 张 · <kbd>F</kbd> 全屏看图
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/images/grid.png"><img src="docs/images/grid.png" width="100%" alt="浅色网格中已选 4 张风景样片，底部显示批量操作栏"></a><br>
      <strong>网格选片</strong> · <kbd>G</kbd><br>
      框选后批量操作，选两张即可对照。
    </td>
    <td width="50%" valign="top">
      <a href="docs/images/compare.png"><img src="docs/images/compare.png" width="100%" alt="深色对照视图中并排显示两张海岸灯塔照片，左图固定为参照"></a><br>
      <strong>双图对照</strong> · <kbd>C</kbd><br>
      固定左图，翻看右图，同步放大看细节。
    </td>
  </tr>
</table>

<p align="center">
  <a href="#开始浏览">快速上手</a> ·
  <a href="#本机辅助选片">辅助选片</a> ·
  <a href="docs/RAW.md">RAW 兼容性</a> ·
  <a href="PERFORMANCE.md">性能实测</a> ·
  <a href="docs/PHOTOS.md">样片与摄影师</a>
</p>

## 开始浏览

日常使用推荐安装版。便携版请完整解压，再双击 `Xuan.exe`。两个版本共用本机的设置和选片记录。

1. **打开相册**　拖入照片或文件夹，或按 `Ctrl + O` 多选文件夹。用 `Ctrl + Shift + O` 追加目录。每个目录只读取当前层。
2. **快速浏览**　用方向键或鼠标侧键翻片。按 `S` 连翻，`Shift + S` 换速，按住 `Backspace` 倒放。暂停后可点选最近 6 张回看。
3. **标记和评分**　`P` 或空格保留，`X` 标为待删，`U` 清除标记。按 `1` 到 `5` 评分，`Shift + 0` 清除评分。两者互相独立，`Ctrl + Z` 可整批撤销。
4. **批量选片**　按 `G` 进入网格，按住 `Ctrl` 加选、`Shift` 连选，或拖动框选。按 `Ctrl + 4` 只看既未标记也未评分的照片。
5. **对照细节**　在网格选两张，按 `C` 并排查看。左图固定，方向键切换右图。按住右键检查焦点，`Y` 切换同步或独立缩放。

<details>
<summary>预览暂停后的回看条</summary>

[![暂停连翻后，画面下方显示最近看过的六张照片](docs/images/recall.png)](docs/images/recall.png)

</details>

<details>
<summary>筛选和整理菜单</summary>

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="docs/images/filters.png"><img src="docs/images/filters.png" width="100%" alt="筛选与排序菜单，可组合标记、最低星级和拍摄参数"></a><br>
      <strong>筛选与排序</strong> · 组合条件，查看符合条件的张数。
    </td>
    <td width="50%" valign="top">
      <a href="docs/images/organize.png"><img src="docs/images/organize.png" width="100%" alt="整理选片结果菜单，分别列出保留、同步 XMP 和待删的照片数量"></a><br>
      <strong>整理</strong> · 分别核对导出、同步和待删数量。
    </td>
  </tr>
</table>

</details>

### 常用快捷键

| 操作 | 快捷键 |
| --- | --- |
| 筛选与排序，可组合标记、最低星级和拍摄参数 | `O` |
| 按相机、镜头、拍摄参数、日期或格式筛选 | `D` |
| 查看全部、保留、待删、未处理 | `Ctrl` + `1` / `2` / `3` / `4` |
| 查看原始尺寸、恢复适应窗口 | `Z` 或双击放到 100%，`0` 恢复 |
| 全屏看图或对照、照片信息、胶片条 | `F` / `I` / `T` |
| 切换深浅色 | `L`，右上角「外观」可选跟随系统 |
| 快捷键帮助 | `F1` 或 [快速指南](QuickStart.txt) |

## 本机辅助选片

**按 `B` 打开「辅助选片」，再按 `Enter` 开始分析。** 按 `Esc` 关闭面板后，分析在后台继续，翻片时自动让出资源。按 `B` 查看进度，面板内按空格暂停或继续。

- **挑出最佳一张**　在结果面板按 `1` 看连拍、`2` 看相似组、`3` 看推荐。双击组封面展开，按 `C` 与推荐图对照。
- **确认选择**　展开组后按 `K` 保留当前图，或在对照时按 `Shift + K` 保留左图。同组其他**未标记且未评分**的照片会标为待删。按 `Ctrl + Z` 整组撤销。
- **复核照片**　在面板中选择 `4` 模糊、`5` 暗部偏多、`6` 高光偏多、`7` 相同预览或 `8` 疑似闭眼。按 `I` 查看清晰度和直方图，检测到眼部时按 `E` 放大复核。

照片只在本机分析，结果仅保留到本次相册关闭或刷新。分析不会自动标记或删除照片。相同预览可能来自不同原片，模糊、曝光和闭眼提示也可能有误，请人工复核。

<details>
<summary>分析依据与隐私</summary>

连拍按同一目录、相机型号和相邻拍摄时间分组。双方都有亚秒时间时，间隔上限为 750 毫秒，否则为 1 秒。相似组按预览的结构和颜色比较，可跨目录查找。缺少可用预览时可能跳过。

开始前可在面板按 `E` 关闭眼部分析。启用时由 Windows ML 在本机 CPU 上运行 [YuNet 和 MediaPipe 模型](assets/models/README.md)，不上传照片、不识别身份、不保存人脸关键点。

</details>

## RAW 与文件操作

支持 Sony ARW、Canon CR2 / CR3、Nikon NEF / NRW、Fujifilm RAF、Panasonic RW2、Olympus ORF、Pentax PEF 和 DNG。浏览时优先读取机内预览，按 `R` 请求传感器解码，`Shift + R` 尝试系统解码。[查看实测机型和限制](docs/RAW.md)

JPEG、PNG、TIFF、BMP、WebP、HEIF 和 HEIC 使用本机可用的 Windows 编解码器。

同一目录中，能唯一配对的同名 RAW 和 JPG 合并显示，点文件名或按 `J` 切换来源。**复制和删除默认包含配对的两个文件**，也可选仅 RAW 或仅 JPG。确认前请核对来源目录和文件数。

**先确认处理范围。** 文件名旁的「操作」只处理当前照片，对照时只处理右图。网格底部选区栏只处理所选照片，顶部「整理」按当前列表处理。

| 操作 | 范围 |
| --- | --- |
| `Ctrl + E` 复制 | 网格所选原文件。未选择时导出当前列表中的保留项，不转码、不覆盖 |
| `Delete` 移入回收站 | 网格所选、单张当前图或对照右图 |
| `Ctrl + Delete` 清理待删 | 当前列表中的待删项，可能涉及多个目录或参照图。折叠组仅处理可见封面 |
| `M` 同步 XMP | 网格所选，未选择时为当前列表。先查看差异，再确认导入或写入 |

删除前需确认，只支持本地固定磁盘的回收站。无法回收时会停止删除。要恢复照片，请先在 Windows 回收站还原，再按 `F5` 刷新。**`Ctrl + Z` 无法还原已回收的文件。**

<details>
<summary>XMP 备份、设置与缓存</summary>

- **XMP**　配对照片共用一份 `.xmp`。仅写入有标记或星级的条目，原片不变。更新前将已有旁车备份为 `.xmp.xuan-*.bak`。导入可撤销，已写入的旁车需从备份恢复。复制和删除照片不会处理旁车或备份。
- **评分**　[标准字段](https://developer.adobe.com/xmp/docs/xmp-namespaces/xmp/) `xmp:Rating` 中，待删为 `-1`，未评分为 `0`，星级为 `1` 至 `5`。Xuan 另存 `xuan:Decision` 和 `xuan:Stars`，第三方软件可能只读取标准评分。
- **设置与选片记录**　存放在 `%LOCALAPPDATA%\Xuan\PhotoBrowser`。新目录尚未创建时沿用已有的 `%LOCALAPPDATA%\Luma\PhotoBrowser`。
- **网格缓存**　默认在本机保存缩略图，容量上限约 512 MiB，可在右上角「设置」中关闭或清理。单张、对照和连翻不依赖此缓存。

</details>

## 性能实测

用机械硬盘上的 2,136 组照片测试开发版 2.1.0。测试机运行 Windows 11，配备 i5-9400F、32 GB 内存和 RTX 2060 SUPER。

| 场景 | 结果 |
| --- | --- |
| 每秒 12 张，连续播放 1 分钟 | 普通浏览和开启分析两轮均按序提交 **720 / 720** 张 |
| 预热后每秒 60 次方向键输入，三轮共 3,600 次 | 全部按时提交，前进 / 返回延迟 P95 为 **2.57 / 2.71 毫秒** |
| 重新打开已缓存的网格 | 可见缩略图就绪耗时中位数 **46.13 毫秒** |

按时提交指延迟小于 16.67 毫秒。计时截至 Direct2D 提交，未计入桌面合成和屏幕刷新。[完整测试与版本对比](PERFORMANCE.md)

## 从源码构建

Xuan 使用 Rust、Win32、Direct2D 和 DirectWrite，无需 WebView。安装 rustup 后，在项目根目录用 PowerShell 构建便携版，压缩包保存在 `dist` 目录。

```powershell
.\build.ps1 -Tests -Package
```

工具链配置、安装包制作、测试命令和代码结构见[开发指南](docs/DEVELOPMENT.md)。
