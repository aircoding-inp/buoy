# Buoy 插件样板

给 [Buoy](https://github.com/aircoding-inp/buoy) 写插件，从这里开始。

> 测试期：接口到 1.0 会再变一次，那时插件要重新编译。

1. 点右上角的「Use this template」，建一个自己的仓库。一个插件一个仓库。
2. 在 `plugin.toml` 里改 `id`、`name`、`author`、`home`、`about`、`tags`，在 `src/lib.rs` 里写它做什么。
3. 推一个和 `version` 一样的标签，例如 `v0.1.0`。几分钟后 Release 里会有 `buoy-plugin.zip`。
4. 在 Buoy 里打开游戏，点「＋」，翻到「导入」，填你的仓库地址。

电脑上不装 Rust 也能发布。想在自己电脑上试，看[教程](教程.md)。

写好了想让更多人用，到[社区插件](https://github.com/aircoding-inp/buoy-plugins)申请收录。

`buoy/` 和这份样板是 [MIT 许可](LICENSE)。你的插件用什么许可由你定，换掉 `LICENSE` 就行。
