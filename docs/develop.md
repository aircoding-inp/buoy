# 开发指南

只想写插件，不用看这里：从[插件样板](https://github.com/aircoding-inp/buoy-plugin-template)开始，教程在里面。插件接口到 1.0 会再变一次。

## 代码在哪

| 文件夹 | 内容 |
|---|---|
| [host/](../host/) | 主程序 `buoy`，和给写插件的人用的 `buoy-dev`；不认识任何游戏 |
| [plugins/](../plugins/) | 各个游戏、全收集指引、写插件用的库、样板、例子 |
| [interface/](../interface/) | 插件接口、名字表、插件清单、外观 |
| [android/](../android/) | 安卓版，和电脑版共用 `host/` |
| [shop/games.toml](../shop/games.toml) | 能下载的游戏和它们的插件 |
| [tools/framecheck/](../tools/framecheck/) | 测叠加层和截图会不会让游戏变卡 |

[plan.md](plan.md) 是方案和性能实测，[interface-notes.md](interface-notes.md) 是写主程序时要顾到的。

## 编译

要 Windows 和 Rust，插件还要 `rustup target add wasm32-unknown-unknown`。

```powershell
cd host
cargo test
cargo build --release
target\release\buoy-dev pack <文件夹> ../plugins/silver ../plugins/collect
```

最后一条把程序和插件放进一个文件夹，用 `buoy.exe --home <文件夹>` 运行，进度和设置就在它的 `data` 里。不写 `--home`，用的是玩家自己的 `%LOCALAPPDATA%\Buoy`。
