<p align="center">
  <img src="docs/images/xuan.png" width="64" height="64" alt="Xuan">
</p>
<h1 align="center">Xuan</h1>

<p align="center">Windows 11 原生 RAW 看图与选片工具<br>把多个文件夹拖进同一个窗口，快速翻片、对照细节、批量打星，找出内容完全相同的原片。</p>

<p align="center">
  <a href="https://github.com/wenyuanw/Xuan/releases/download/v2.3.0/Xuan-Setup-2.3.0-x64.exe"><img src="docs/images/download-setup.svg" width="144" height="40" alt="下载安装版（EXE）"></a>&nbsp;
  <a href="https://github.com/wenyuanw/Xuan/releases/download/v2.3.0/Xuan-Windows-x64.zip"><img src="docs/images/download-portable.svg" width="144" height="40" alt="下载便携版（ZIP）"></a>
  <br>
  <sub>Windows 11 x64　·　<a href="https://github.com/wenyuanw/Xuan/releases/tag/v2.3.0">v2.3.0 更新说明与校验值</a></sub>
</p>

<p align="center">
  <a href="#开始浏览">快速上手</a> ·
  <a href="#检测重复照片">重复照片</a> ·
  <a href="#本机辅助选片">辅助选片</a> ·
  <a href="#raw-与文件操作">文件操作</a> ·
  <a href="#万张相册实测">万张相册实测</a> ·
  <a href="docs/RAW.md">RAW 兼容性</a> ·
  <a href="docs/PHOTOS.md">样片与摄影师</a>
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

## 开始浏览

日常使用推荐安装版。使用便携版时，请完整解压 ZIP 再运行 `Xuan.exe`。升级前先关闭 Xuan，两个版本共用本机的设置和选片记录。

1. **打开照片**　拖入照片或文件夹，或按 `Ctrl + O` 多选文件夹。用 `Ctrl + Shift + O` 追加目录。每个目录只读取当前层。
2. **快速浏览**　按 `←` / `→` 逐张翻看，或按 `S` 连翻。`Shift + S` 切换速度，按住 `Backspace` 倒放。暂停后可从最近 6 张中点选回看。
3. **批量选片**　按 `G` 打开网格，拖动框选，或按住 `Ctrl` 加选、`Shift` 连选。选两张按 `C` 并排对照，方向键切换右图，按住鼠标右键检查焦点。
4. **标记和评分**　按 `P` 或空格保留，`X` 标为待删，`U` 清除标记。按 `1` 到 `5` 打星，`Shift + 0` 清除星级。标记和星级互相独立，`Ctrl + Z` 可整批撤销。
5. **筛选和导出**　按 `O` 组合标记、最低星级和拍摄参数。按 `Ctrl + E` 复制网格选中的原文件。没有临时选区时，导出当前列表中的保留项。

**第一次筛选大相册**　按 `D` 打开拍摄参数面板，选择相机、镜头、日期等条件。首次读取拍摄信息时可以按 `Esc` 继续选片，稍后再按 `D` 查看进度。重开相册会复用本机索引。目录有变化时，按 `F5` 刷新。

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
      <a href="docs/images/organize.png"><img src="docs/images/organize.png" width="100%" alt="整理菜单，含导出、同步 XMP、清理待删和检测重复照片入口"></a><br>
      <strong>整理</strong> · 导出、同步 XMP、清理待删或检测重复照片。
    </td>
  </tr>
</table>

</details>

### 常用快捷键

| 操作 | 快捷键 |
| --- | --- |
| 标记后自动前进 | `A` |
| 放大或缩小网格缩略图 | `Ctrl` + 滚轮 |
| 对照时切换同步或独立缩放 | `Y` |
| 筛选与排序 | `O` |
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

## 检测重复照片

在 **整理 → 检测重复照片** 勾选已打开的文件夹，按 `Enter` 开始。Xuan 在本机逐字节比较原文件，**只把内容完全相同的照片归为一组**。文件名可以不同，RAW + JPG 配对时两种文件都必须一致。仅构图相似或预览相同的照片请在[辅助选片](#本机辅助选片)中查看。

[![逐组复核重复照片，右侧按来源文件夹选择保留哪一份，底部显示其余重复组](docs/images/duplicates.png)](docs/images/duplicates.png)

- **检测范围**　只检查所选目录的当前层，跳过已标待删的照片。筛选条件和网格选区不会缩小检测范围。按空格暂停或继续，按 `Esc` 取消。
- **逐组复核**　按 `←` / `→` 切换组，按 `Z` 放大预览。核对来源路径，选择要留下的那份，再把其余副本标为待删。想留下整组时点「跳过本组」。已评分、已标保留的照片都会留下。
- **批量处理**　可指定优先保留的文件夹。勾选要处理的组，按目录核对副本数、文件数和大小后确认。程序会重新比较原文件，有文件变化或读取失败时取消本批标记。

**复核只标记待删，原文件仍在原处。** 按 `Ctrl + Z` 可以整批撤销。检测结果不随相册保存，待删标记随选片记录保存。要移入回收站，需在「整理 → 清理待删照片」中单独确认，请一并核对之前标记的照片。

## RAW 与文件操作

支持 Sony ARW、Canon CR2 / CR3、Nikon NEF / NRW、Fujifilm RAF、Panasonic RW2、Olympus ORF、Pentax PEF 和 DNG。浏览时优先读取机内预览，按 `R` 请求传感器解码，`Shift + R` 尝试系统解码。[查看实测机型和限制](docs/RAW.md)

JPEG、PNG、TIFF、BMP、WebP、HEIF 和 HEIC 使用本机可用的 Windows 编解码器。

同一目录中，能唯一配对的同名 RAW 和 JPG 合并显示，点文件名或按 `J` 切换来源。**复制和删除默认包含配对的两个文件**，也可选仅 RAW 或仅 JPG。确认前请核对来源目录和文件数。

**按 `X` 只会标记待删，文件仍留在原目录。** 文件名旁的「操作」只处理当前照片，对照时只处理右图。网格底部选区栏只处理所选照片，顶部「整理」中的导出、同步和清理按当前列表处理。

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
- **设置与选片记录**　标记和星级按来源目录保存，日常修改只更新涉及的目录。数据存放在 `%LOCALAPPDATA%\Xuan\PhotoBrowser`。新目录尚未创建时沿用已有的 `%LOCALAPPDATA%\Luma\PhotoBrowser`。
- **拍摄参数索引**　筛选和拍摄时间排序共用 `exif-v1`。重开或刷新后，Xuan 会核对 RAW 和配对 JPEG 的文件名、大小与修改时间，只补读新增、变化或上次读取失败的照片。关闭程序后可删除 `exif-v1` 以重建索引。
- **网格缓存**　默认在本机保存缩略图，容量上限约 512 MiB。网格停稳后会沿浏览方向提前生成附近的缩略图。可在右上角「设置」中关闭或清理缩略图缓存。单张、对照和连翻不依赖此缓存。
- **目录扫描**　自动跳过零字节文件和已确认的 AppleDouble 元数据文件。原文件仍保留在原目录中。

</details>

## 万张相册实测

用 **8 个文件夹、10,087 组实拍照片**测试 Xuan 2.2.0。测试机为 Windows 11、i5-9400F、32 GB 内存和 RTX 2060 SUPER，照片分布在 SATA 机械硬盘和 NVMe 固态硬盘上。

| 场景 | 2.1.0 | 2.2.0 |
| --- | ---: | ---: |
| 已完成索引，重启后按 `D` 打开筛选 | 1,760 ms | **46 ms** |
| 全部照片已打星，改一张后保存 | 49.56 ms | **9.45 ms** |
| 机械硬盘首次跨区跳转，整屏缩略图就绪 | 448.98 ms | **370.55 ms** |
| 两盘混合跳转，首轮整屏就绪 | 104.90 ms | 298.79 ms |
| 两盘混合跳转，首轮整屏就绪 P95 | 563.32 ms | **408.66 ms** |

除 P95 外，表中均为中位数。首次建立索引仍需读取文件头。网格测试保留了 Windows 文件缓存，两版首轮访问的照片不同，混合跳转的中位数受快慢盘样本分布影响。

**连续翻片**　每秒约 60 次方向键输入，10,086 次预览均在 16.67 ms 内提交给 Direct2D，延迟 P95 为 **2.17 ms**，进程工作集峰值为 **233.8 MiB**。计时不含屏幕刷新。[查看测试方法、缓存条件和完整结果](PERFORMANCE.md)

## 从源码构建

Xuan 使用 Rust、Win32、Direct2D 和 DirectWrite，无需 WebView。安装 rustup 后，在项目根目录用 PowerShell 构建便携版，压缩包保存在 `dist` 目录。

```powershell
.\build.ps1 -Tests -Package
```

工具链配置、安装包制作、测试命令和代码结构见[开发指南](docs/DEVELOPMENT.md)。按钮、菜单、分段切换、照片卡片和对话框的深浅色预览见[原生 UI 组件](docs/COMPONENTS.md)。
