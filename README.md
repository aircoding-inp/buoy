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
- **安卓**（测试版）：安卓 10 以上、64 位，直接安装

打开后在插件广场选游戏，下载地图，点「开始」，回到游戏就能用。遇到问题看[使用手册](docs/manual.md)。

## 亮点功能

- **一路带着走**：屏幕上方是下一个目标的方向和距离，小地图上画出路线，拿完一个接着带你去下一个
- **大地图一眼看全**：打开游戏的大地图，没收集的都标在上面
- **自动记录**：拿到的自动记上，白银之城里记错了还会自动放回路线
- **实景图和做法**：走近了就出现点位的照片，解谜怎么解、入口在哪，直接看
- **探索迷雾**：白银之城哪里还没跑过，一个按键盖在大地图上
- **和游戏对账**：读出游戏自己显示的收集数，告诉你每个地区还差几个
- **只收想要的**：按地区和种类挑，不想去的稍后再去
- **进度是你的**：收集记录能导出、导入，白银之城的还能和网页地图 [Gucia Library](https://github.com/Mercynuonuo/gucia-library-map) 互通
- **插件随便加**：每个功能都是插件，谁都能写，填个 GitHub 地址就能装

Buoy 靠看屏幕认出你在哪，操作始终在你自己手里。

## 支持的游戏

| 游戏 | 实景图 | 自动记录 | 对账 | 安卓 |
|---|:-:|:-:|:-:|:-:|
| 白银之城 | ✓ | ✓ | | ✓ |
| 原神 | ✓ | 神瞳 | | ✓ |
| 鸣潮 | ✓ | 部分 | 部分 | ✓ |
| 明日方舟：终末地 | | | ✓ | ✓ |
| 崩坏：星穹铁道 | ✓ | | ✓ | |
| 无限暖暖 | ✓ | 部分 | ✓ | |
| 蓝色星原：旅谣 | | 部分 | | ✓ |
| 异环 | 部分 | 部分 | | ✓ |
| 燕云十六声 | ✓ | | | ✓ |

除白银之城外都是测试版。各个游戏还缺什么，见[使用手册](docs/manual.md#各个游戏)。

## 加入我们

- **反馈问题**：点软件右上角的「反馈」，或者来 QQ 群 1134761752、提 [Issue](https://github.com/aircoding-inp/buoy/issues)
- **写插件**：从[插件样板](https://github.com/aircoding-inp/buoy-plugin-template)开始，教程在里面；写好后到[社区插件](https://github.com/aircoding-inp/buoy-plugins)申请收录，所有人都能搜到
- **改主程序**：代码在哪、怎么编译，见[开发指南](docs/develop.md)

## 致谢

### 地图数据

点位、底图和图标由程序直接从原处下载到你的电脑，这个仓库里没有。感谢这些项目：

- 白银之城：[Gucia Library](https://github.com/Mercynuonuo/gucia-library-map)、[寻迹图鉴](https://github.com/XinLinYu/silver-palace-map-companion)
- 原神：官方大地图、[genshin-map-data](https://github.com/kxxoling/genshin-map-data)
- 明日方舟：终末地：官方大地图、[Endfield-Map-CLS](https://github.com/Lemon-miaow/Endfield-Map-CLS)
- 崩坏：星穹铁道：[StarRailMap](https://github.com/CodeNomad42-0/StarRailMap) 保存的官方地图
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

如果 Buoy 帮到了你，点一个 Star 吧，就在网页右上角。
