# 浮标 Buoy

> [!IMPORTANT]
> **本项目完全免费，禁止售卖。花钱买到的都是倒卖，请马上退款并举报卖家。**
>
> **QQ 交流群：1134761752**

盖在游戏上面的一层指引。只看屏幕、只画自己的窗口；不注入，不读游戏内存，不发按键。功能都是插件，主程序不认识任何游戏。

第一个功能是《白银之城》的收集：上方显示下一个目标的方向和距离，小地图上画路径。

## 下载

[下载最新版](https://github.com/aircoding-inp/buoy/releases/latest)，解压到一个文件夹，运行 `buoy.exe`。更新时解压覆盖，进度在 `data` 文件夹里，不会丢。

程序没有数字签名，Windows 可能会拦一下：点「更多信息」→「仍要运行」。只从这里下载。

## 用之前

- 这是第三方工具，和游戏官方无关。国服公告禁止使用第三方辅助工具，国际服禁止自动化工具，两边都没有提到叠加层。它会不会被处罚，不知道。
- 只在一台电脑上用过：Windows 11，2560×1440，无边框窗口。

## 地图数据

第一次进入《白银之城》时点「下载地图」，约 6 MB，只存在自己电脑上。

地图、点位和照片来自玩家项目 [Gucia Library](https://github.com/Mercynuonuo/gucia-library-map)，图标来自[寻迹图鉴](https://github.com/XinLinYu/silver-palace-map-companion)。程序直接从这两个项目的仓库下载，这里不转存。

## 从哪里看起

- [interface/](interface/)：插件接口、名字表、插件清单、外观
- [plugins/](plugins/)：白银之城、收集、写插件用的库、新插件的样板、例子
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

[PolyForm Noncommercial 1.0.0](LICENSE.md)：可以学习、研究、修改、分发，不能商用。引用的他人成果见 [NOTICE.md](NOTICE.md)。
