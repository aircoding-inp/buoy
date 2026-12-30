# 浮标 Buoy

> [!IMPORTANT]
> **本项目完全免费，禁止售卖。花钱买到的都是倒卖，请马上退款并举报卖家。**
>
> **QQ 交流群：1134761752**

盖在游戏上面的一层指引。只看屏幕、只画自己的窗口；不注入，不读游戏内存，不发按键。功能都是插件，主程序不认识任何游戏。

第一个功能是全收集指引：上方显示下一个目标的方向和距离，小地图上画路径，打开的大地图上标出没收集的。收集记录可以存成文件，白银之城的能和网页地图 [Gucia Library](https://github.com/Mercynuonuo/gucia-library-map) 互相导入。

## 下载

到[下载页](https://buoy-shop.pages.dev/)下载，也可以从 [GitHub](https://github.com/aircoding-inp/buoy/releases/latest) 下载。Windows 版解压到一个文件夹，运行 `buoy.exe`，在插件广场里下载要用的游戏。安卓版是测试版，要安卓 10 以上、64 位，有 7 个游戏：白银之城、原神、鸣潮、终末地、蓝色星原、异环、燕云十六声，还没有无限暖暖和星穹铁道；开始时只共享游戏，地图上才会画路线（安卓 15 起）。

程序、插件、地图数据各自更新：程序在右上角的设置里更新，插件在插件广场里更新，地图数据每天自动查一次，也可以在游戏的「游戏内显示」里点「更新」。进度在 `data` 文件夹里，更新和删除插件都不会丢。

从 0.1.0 升级：解压覆盖一次，以后在程序里更新。

程序没有数字签名，Windows 可能会拦一下：点「更多信息」→「仍要运行」。只从上面两个地方下载。

## 用之前

- 这是第三方工具，和游戏官方无关。国服公告禁止使用第三方辅助工具，国际服禁止自动化工具，两边都没有提到叠加层。它会不会被处罚，不知道。
- 我们自己只在一台电脑上用过：Windows 11，2560×1440，无边框窗口。
- 安卓版只在模拟器里用过，没有在真手机上试过。
- 在真游戏里用过的只有《白银之城》。标着「测试版」的，只拿网上公开的截图对过位置。

## 反馈问题

点右上角的「反馈」，写下问题，可以附上截图，点「发送」，会得到一个编号。位置不对时先按一下 `Alt+Shift+J`，当时的画面会留在日志里。发不出去时可以存成文件，发到 QQ 群。

只有点了「发送」才会上传：你写的字、联系方式、截图，和运行日志（可以关掉）。它们经过 Cloudflare 到我们自己的服务器，只用来查问题，服务器上最多放 30 天。不发送，日志就只在自己电脑上。

日志里有版本、显卡和分辨率、运行经过、耗时，以及出错时的小地图小图；在打开的大地图上按键时，留的是地图那一块。没有整屏截图、账号和用户名。发之前可以点「查看」。

## 地图数据

第一次进入一个游戏时点「下载」。程序直接从下面这些地方下载，只存在自己电脑上，这里不转存。

| 游戏 | 点位 | 已知的缺口 |
|---|---|---|
| 白银之城 | [Gucia Library](https://github.com/Mercynuonuo/gucia-library-map)，图标来自[寻迹图鉴](https://github.com/XinLinYu/silver-palace-map-companion) | |
| 原神 | 官方大地图，随官方更新；每个点的说明来自 [genshin-map-data](https://github.com/kxxoling/genshin-map-data)（MIT） | 地下有三分之一认不出位置；小地图要设成固定朝北 |
| 鸣潮 | 官方大地图，随官方更新 | |
| 终末地 | 官方大地图，随官方更新；谷地像差的底图来自 [Endfield-Map-CLS](https://github.com/Lemon-miaow/Endfield-Map-CLS)（MIT） | |
| 崩坏：星穹铁道 | [StarRailMap](https://github.com/CodeNomad42-0/StarRailMap) 保存的官方地图 | 没有千星城；星穹列车、晖长石号、以太战线等几处认不出位置 |
| 无限暖暖 | 官方大地图，随官方更新 | 没有星海和家园 |
| 蓝色星原：旅谣 | [素素地图](https://lsxy.susudesu.com)（CC BY-NC 4.0），随它更新 | |
| 燕云十六声 | [17173 大地图](https://map.17173.com/yysls)，底图来自官网 | 没有猫戏和碧水；秦川和皇宫里还认不出位置 |
| 异环 | [MaaNTE-Map](https://github.com/Maa-NTE/MaaNTE-Map)（AGPL-3.0），泊暮区和东岛的底图来自 [MapSource](https://github.com/Maa-NTE/MapSource) | 实景图只有丢失的钱包有 |

绝区零没有插件：没有找到公开的收集点位坐标。

游戏的图片也一样：程序从官网或官方商店页下载，只存在自己电脑上，版权归各游戏公司。地址在 [shop/games.toml](shop/games.toml) 里。不想用，可以在「游戏内显示」里换成自己的图。

## 写插件

谁都能写，一个插件一个 GitHub 仓库：从[插件样板](https://github.com/aircoding-inp/buoy-plugin-template)开始，教程在里面。写好后在「插件广场」点「导入插件」，填仓库地址；想让更多人用，到[社区插件](https://github.com/aircoding-inp/buoy-plugins)申请收录。这部分还在测试期，接口到 1.0 会再变一次。

导入的插件没有人审核过，只安装你信任的。插件看得到游戏画面，不能按键、不能读写你的文件；只能从安装前列出的地址下载。

## 从哪里看起

- [interface/](interface/)：插件接口、名字表、插件清单、外观
- [plugins/](plugins/)：各个游戏、全收集指引、写插件用的库、新插件的样板、例子
- [shop/games.toml](shop/games.toml)：插件广场里列出的游戏
- [host/](host/)：主程序 `buoy`，和给写插件的人用的 `buoy-dev`
- [docs/plan.md](docs/plan.md)：方案、性能实测、步骤；[docs/interface-notes.md](docs/interface-notes.md)：写主程序时要顾到的
- [tools/framecheck/](tools/framecheck/)：测叠加层和截图会不会让游戏变卡

## 编译

要 Windows 和 Rust，插件还要 `rustup target add wasm32-unknown-unknown`。

```powershell
cd host
cargo test
cargo build --release
target\release\buoy-dev pack <文件夹> ../plugins/silver ../plugins/collect
```

最后一条把程序和插件放进一个文件夹，运行其中的 `buoy.exe`。进度和设置在它的 `data` 里。

## 许可

[PolyForm Noncommercial 1.0.0](LICENSE.md)：可以学习、研究、修改、分发，不能商用。写插件要用的 `interface/`、`plugins/library`、`plugins/template`、`plugins/examples` 是 MIT，你的插件用什么许可由你定。引用的他人成果见 [NOTICE.md](NOTICE.md)。
