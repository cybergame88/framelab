# 为 FrameLab 做贡献

[Tiếng Việt](../../CONTRIBUTING.md) | [English](../en/CONTRIBUTING.md) | **简体中文**

## 准备

- 64 位 Windows 10 或 11
- Rust 1.99.1 或更高版本
- Node.js 22.12 或更高版本
- Visual Studio Build Tools，包含 C++

## 构建

```
cd src
node app/ui/build.mjs
cargo build --release -p framelab-app
C:\temp_build\framelab\release\framelab-app.exe
```

所有构建结果和 `node_modules` 都位于 `C:\temp_build`，不在仓库中。请先构建界面，因为应用程序会把界面嵌入 exe 文件。

## 测试

| 命令，在 `src` 中运行 | 测试内容 |
|---|---|
| `cargo test --workspace` | 引擎、TCP、桥接、远程连接 |
| `cargo test -p framelab-io --test serial -- --ignored` | 虚拟串口。需要安装 usbip-win2 驱动 |
| `cargo clippy --workspace --all-targets -- -D warnings` | Rust 代码中的常见错误 |
| `node app/ui/build.mjs --e2e` | 通过 WebView2 操作真实应用。请先构建 release 版本 |

自动更新的测试需单独运行：在 `C:\temp_build\framelab-ui\work` 中执行 `node e2e/update.mjs`，并把变量 `FRAMELAB_SOURCE` 指向 `src` 文件夹。完成后请重新构建应用程序。

## 约定

- 引擎（`framelab-core`）不进行 I/O，也不读取时钟。
- 新增的库必须使用 MIT、BSD、Apache-2.0 或同等许可证。请勿复制 GPL 代码。
- 界面文字用越南语写在 `tr("…")` 中，英文和中文翻译位于 `app/ui/src/i18n.ts`。缺少翻译时构建会失败。
- 应用内帮助位于 `app/ui/src/help/`。三种语言必须有相同的小节、表格和图片。语法说明在 `Help.tsx` 开头。
- 界面变化后请重新截取帮助图片：`node e2e/pictures.mjs`，运行方式与上面的自动更新测试相同。
- 代码注释和提交信息使用越南语。issue 和 pull request 可以使用英语。

## 提交更改

1. 较大的更改请先创建 issue，商定做法。
2. 每个 pull request 只做一件事，并为修改的部分附上测试。
3. 把用户可见的更改写入[更新日志](CHANGELOG.md)的“未发布”部分，尽可能提供三种语言。

贡献内容按本项目的 Apache-2.0 许可证发布。

## 发布

1. 修改 `src/Cargo.toml` 和 `src/app/src-tauri/tauri.conf.json` 中的版本号，然后运行 `cargo update -w`。
2. 在 `src/release/notes.json` 和[更新日志](CHANGELOG.md)中写明新内容。
3. 推送标签 `v<版本>`。GitHub Actions 会进行测试、打包、签名和发布。

更新包使用 secret `FRAMELAB_SIGNING_KEY` 中的密钥签名，见 [key.mjs](../../src/release/key.mjs)。构建过程看不到此密钥：[make.mjs](../../src/release/make.mjs) 打包，然后由 [sign.mjs](../../src/release/sign.mjs) 在单独的 job 中签名。在 GitHub 上手动运行 Release 工作流只会构建，不会发布。
