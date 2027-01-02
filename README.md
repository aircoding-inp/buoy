<div align="center">

<picture>
<source media="(prefers-color-scheme: dark)" srcset="docs/banner-dark.webp" />
<img alt="Buoy" src="docs/banner.webp" width="100%" />
</picture>

<br>

<a href="https://github.com/aircoding-inp/buoy/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/aircoding-inp/buoy?label=%E7%89%88%E6%9C%AC&color=ffa552&labelColor=262a5e"></a>
<img alt="平台" src="https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Windows%20%7C%20Android-ffa552?labelColor=262a5e">
<a href="https://github.com/aircoding-inp/buoy/releases"><img alt="下载次数" src="https://img.shields.io/github/downloads/aircoding-inp/buoy/total?label=%E4%B8%8B%E8%BD%BD&color=ffa552&labelColor=262a5e"></a>
<a href="https://github.com/aircoding-inp/buoy"><img alt="Stars" src="https://img.shields.io/github/stars/aircoding-inp/buoy?color=ffa552&labelColor=262a5e"></a>

纯视觉方案实时路径规划和指引，适配原神、鸣潮、燕云等主流大世界探索游戏

[下载](https://buoy-shop.pages.dev/) · [视频演示](https://www.bilibili.com/video/BV1bc2MzqEs6/) · [使用手册](docs/manual.md) · [写插件](https://github.com/aircoding-inp/buoy-plugin-template) · QQ 群 1134761752

</div>

> [!IMPORTANT]
> **完全免费，禁止售卖。花钱买到的都是倒卖，请马上退款并举报卖家。**

## 下载与安装

到[下载页](https://buoy-shop.pages.dev/)或 [Releases](https://github.com/aircoding-inp/buoy/releases/latest) 下载。

- **Windows**：解压到一个文件夹，运行 `buoy.exe`
- **安卓**：安卓 10 以上、64 位，直接安装

首次使用：选择游戏，安装「全收集指引」插件，在「快速开始」中勾选地区与收集物，点击「开始指引」后进入游戏。详见[使用手册](docs/manual.md)。

## 功能

- **共创地图**：每个游戏提供一张由全体玩家共同维护的地图。标记、实景提示与截图发布后，其他玩家随即可见；找不到的点位可以发起求助，由其他玩家解答。
- **实时指引**：在游戏画面上显示下一个目标的方向与距离，并在小地图上绘制路线；沿他人走过的路线行进时给出逐步提示，也可以在地图上任选一处前往。
- **路线编辑**：可录制实际走过的路线，也可在地图上绘制、拖动、自动排序，每一步均可撤销。
- **地图编辑**：在游戏地图上移动、添加、删除地点，或在当前位置放置标记；地下与建筑内部按楼层显示。
- **自动记录与对账**：识别游戏内的拾取并自动记录；读取游戏显示的收集数，按地区列出尚未收集的数量，统一汇总于收集册。
- **多端同步**：Windows 与安卓登录同一账号后，收集记录自动合并，数据在本机加密后上传。
- **按键自定义**：支持单键、组合键、鼠标侧键与手柄。
- **插件**：按游戏选择安装，各自更新与开关；任何人都可以编写，填写 GitHub 地址即可安装。

Buoy 通过识别屏幕画面确定位置，所有操作由玩家本人完成。

## 支持的游戏

| 游戏 | PC | 安卓 | 自动记录 | 对账 |
|---|:-:|:-:|---|:-:|
| 白银之城 | ✓ | ✓ | 宝箱、邮筒、包裹、4 种解谜 | |
| 原神 | ✓ | ✓ | 神瞳 | |
| 崩坏：星穹铁道 | ✓ | ✓ | 已集齐的地区 | ✓ |
| 鸣潮 | ✓ | ✓ | 宝箱 | |
| 明日方舟：终末地 | ✓ | ✓ | 已集齐的地区 | ✓ |
| 无限暖暖 | ✓ | | 奇想星、灵感露珠、宝箱 | ✓ |
| 蓝色星原：旅谣 | ✓ | ✓ | 探索挑战 | |
| 异环 | ✓ | ✓ | 谕石 | |
| 燕云十六声 | ✓ | ✓ | | |

九个游戏均支持共创地图、路线与标记。自动记录：识别游戏内的拾取并记入收集记录；对账：读取游戏显示的收集数。

各游戏尚未覆盖的内容见[使用手册](docs/manual.md#各个游戏)。

## 加入我们

- **反馈问题**：点右上角的「反馈」，或者来 QQ 群 1134761752、提 [Issue](https://github.com/aircoding-inp/buoy/issues)
- **写插件**：从[插件样板](https://github.com/aircoding-inp/buoy-plugin-template)开始，教程在里面；写好后到[社区插件](https://github.com/aircoding-inp/buoy-plugins)申请收录，所有人都能搜到
- **改主程序**：代码在哪、怎么编译，见[开发指南](docs/develop.md)

## 致谢

### 地图数据

点位、底图和图标由程序直接从原处下载到你的电脑，这个仓库里没有；放在 GitHub 上的那部分在原处连不上时，由 Buoy 的服务器原样转给你。感谢这些项目：

- 白银之城：[Gucia Library](https://github.com/Mercynuonuo/gucia-library-map)、[寻迹图鉴](https://github.com/XinLinYu/silver-palace-map-companion)
- 原神：官方大地图、[genshin-map-data](https://github.com/kxxoling/genshin-map-data)
- 明日方舟：终末地：官方大地图、[Endfield-Map-CLS](https://github.com/Lemon-miaow/Endfield-Map-CLS)
- 崩坏：星穹铁道：[StarRailMap](https://github.com/CodeNomad42-0/StarRailMap) 保存的官方地图，之后的新地区来自官方大地图
- 鸣潮、无限暖暖：官方大地图
- 蓝色星原：旅谣：[素素地图](https://lsxy.susudesu.com)（CC BY-NC 4.0）
- 异环：[MaaNTE-Map](https://github.com/Maa-NTE/MaaNTE-Map)（AGPL-3.0）、[MapSource](https://github.com/Maa-NTE/MapSource)
- 燕云十六声：[17173 大地图](https://map.17173.com/yysls)、官网

### 参考过的项目

[寻迹图鉴](https://github.com/XinLinYu/silver-palace-map-companion)的路线规划、[Whimbox](https://github.com/nikkigallery/Whimbox) 的小地图测量，完整名单见 [NOTICE.md](NOTICE.md)。

### 贡献者

感谢每一位反馈问题、写代码的朋友。

[![贡献者](https://contrib.rocks/image?repo=aircoding-inp/buoy)](https://github.com/aircoding-inp/buoy/graphs/contributors)

## 声明

- 软件按 [PolyForm Noncommercial 1.0.0](LICENSE.md) 开放源代码：可以学习、修改、分发，不能商用。写插件要用的 `interface/`、`plugins/library`、`plugins/template`、`plugins/examples` 是 MIT，你的插件用什么许可由你定。
- Buoy 由玩家自制，和各游戏官方无关，免费，仅供学习交流使用。
- 游戏的名字、图片版权归各游戏公司。

如果 Buoy 对你有帮助，欢迎点亮 Star。
