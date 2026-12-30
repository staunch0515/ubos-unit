# UBOS 开发者套件 0.3.0（预览版）— 快速上手

大约五分钟：从零开始写出你自己的业务包（*Buk*），装到本机的 UBOS Server 上，并在浏览器里看到自动生成的界面。

> **预览版——仅供评估使用，不得再分发。** 保留所有权利；许可条款随后提供（见 `LICENSE.txt`）。
> 套件只包含二进制程序、一个示例 Buk 和 Buk 开发参考，不包含 UBOS 的源代码。本套件基于 BPA 1.0，接口——`forge` 的命令、
> Server 的选项、HTTP 路由——都可能变化。下面的开发用 Server 把所有数据放在内存里，并使用固定口令：
> 绝不要把它暴露到网络上。

## 套件内容

| 路径 | 内容 |
|---|---|
| `bin/forge` | Forge：生成脚手架、检查、测试、打包、签名、验证 Buk |
| `bin/ubos-server` | UBOS Server（Linux 上是静态二进制）；这里用作开发节点 |
| `bin/ubos-dev-install` | 辅助脚本：把已签名、已验证的 Buk 装到开发用 Server 上（需要 `curl`） |
| `web/` | Web 客户端，由 Server 在 `/app` 提供：所有页面都根据已安装的 Buk 生成 |
| `examples/rooms/` | 一个完整的 Buk（会议室预订 1.0）：模型、逻辑、生命周期、审批、角色、测试；以及两把演示密钥 |
| `reference/` | Buk 开发参考（正文为英文）：Forge 接受的每一种文件、关键字和能力，可运行的示例 Buk（`reference/examples/`）、配方、陷阱与限制，以及给 AI 的工作约定（`reference/templates/CLAUDE.md`，同一内容另存为 `AGENTS.md`）。入口是 `reference/README.md`；中文导读是 `reference/zh/README.zh.md` |
| `LICENSE.txt` | 仅供评估使用，不得再分发；保留所有权利；许可条款随后提供 |
| `VERSION`、`SHA256SUMS` | 套件的构建信息；每个文件的校验和 |

Windows 套件只含 `forge.exe`、示例和开发参考：第 1 至 4 步可以在 Windows 上完成（Git Bash 或 PowerShell）；
第 5 至 7 步请使用 Linux 套件（WSL 可以）或 macOS 套件。

## 0. 解包

（Windows 套件是 `.zip`：用资源管理器或 `tar -xf` 解开，然后在 Git Bash 里同样设置 `KIT` 和 `PATH`。）

```
tar -xzf ubos-devkit-0.3.0-*.tar.gz
cd ubos-devkit-0.3.0-*/
export KIT="$PWD"
export PATH="$KIT/bin:$PATH"
```

## 1. 新建一个 Buk

```
mkdir -p "$HOME/ubos-quickstart"
cd "$HOME/ubos-quickstart"
forge new acme.notes
cd acme.notes
```

`forge new` 写出五个文件：

| 文件 | 内容 |
|---|---|
| `forge.toml` | 项目和 Buk 的清单：名称、版本、发布者、命名空间 |
| `model/notes.yaml` | 一个类 `NotesItem`，有字段 `title`、`quantity` 和一条校验规则 |
| `seed/sample.yaml` | Buk 自带的一个对象 |
| `tests/notes.yaml` | Buk 的一个场景测试（`kind: buk`）：`forge test` 运行它，`forge pack` 把它一起打包 |
| `docs/README.md` | 项目的常用命令 |

## 2. 修改模型

打开 `model/notes.yaml`，在 `quantity` 下面加第三个字段（缩进相同）：

```
      - {name: note, label: Note, description: A free remark, type: text}
```

再给自带的对象填上这个字段：把 `seed/sample.yaml` 里 `body:` 那一行改成

```
    body: {title: Sample, quantity: 1, note: Hello from my first Buk}
```

## 3. 检查和测试

```
forge check
forge test
```

`forge check` 的最后一行是 `0 findings, 0 errors`；`forge test` 在内存中的 UBOS 里运行场景，
最后一行是 `1 of 1 tests passed on memory`。可以故意改错试试——比如把种子数据改成 `quantity: 0`，
类的校验规则会拒绝它——然后再运行这两个命令。

## 4. 打包、签名、验证

Server 只安装带签名、并附有验证记录的 Buk 归档。套件自带两把演示密钥
（`examples/rooms/keys/`——是公开的，**不是机密**）：

```
forge pack
forge sign dist/acme.notes-0.1.0.buk --key "$KIT/examples/rooms/keys/demo-publisher.key" \
    --publisher dist/publisher.json
forge verify dist/acme.notes-0.1.0.buk --publishers dist/publisher.json \
    --key "$KIT/examples/rooms/keys/demo-verifier.key" --did did:web:verifier.acme.example \
    --verifier dist/verifier.json
```

`forge verify` 把归档装进一个干净的内存 UBOS，执行十项检查（签名、ABI、能力、命名空间、lens、
逻辑、自带的场景……），并写出带签名的记录 `dist/acme.notes-0.1.0.verification.json`。
此时 `dist/` 里有归档、验证记录，以及发布者和验证者的 DID 文档。

密钥文件是 64 个十六进制字符的 Ed25519 种子。正式使用时请自己生成，并放在项目之外：
`head -c 32 /dev/urandom | od -An -v -tx1 | tr -d ' \n' > my-publisher.key`。

## 5. 启动开发用 Server

在第二个终端里（同样按第 0 步设置 `KIT`），或者在命令末尾加 `&` 放到后台：

```
"$KIT/bin/ubos-server" --memory --preset dev --admin admin:dev-password --web "$KIT/web"
```

它监听 `http://127.0.0.1:8080`（换端口用 `--listen 127.0.0.1:9000`），数据全部在内存里，
创建管理员 `admin`（口令 `dev-password`），并在 `/app` 提供 Web 客户端。
`curl http://127.0.0.1:8080/readyz` 的回答里有 `"status":"ready"` 和 `"preset":"dev"`。

程序的登录方式和 Web 客户端一样，得到一个 bearer 令牌：

```
curl -s -X POST http://127.0.0.1:8080/api/v1/identity/sign-in \
    -H 'content-type: application/json' \
    -d '{"username":"admin","password":"dev-password"}'
```

回答里有 `"token":"…"`；之后的请求带上 `Authorization: Bearer <token>`。

## 6. 安装 Buk

```
ubos-dev-install dist/acme.notes-0.1.0.buk
```

这个辅助脚本通过 HTTP 做运维人员要做的事：以 `admin` 登录，创建第二个管理员 `checker`
（变更必须由作者以外的人批准），信任发布者和验证者，把安装作为一个变更集暂存，然后提交、
批准、合并。它是一个很短的 shell 脚本——想了解路由可以直接读它。最后它打印
`acme.notes 0.1.0 is installed`。

通过 REST 接口读回自带的对象（`<token>` 来自第 5 步）：

```
curl -s http://127.0.0.1:8080/api/v1/acme/NotesItem/sample -H "Authorization: Bearer <token>"
```

## 7. 查看生成的界面

打开 <http://127.0.0.1:8080/app/>，用 `admin` / `dev-password` 登录。导航栏列出 Server 上的类，
选择 **NotesItem**。列表里是自带的对象，并有你加的 `Note` 列；**New** 打开根据模型生成的表单——
把数量填成 0，可以看到类的校验规则拒绝它。这些界面没有一行是为这个 Buk 写的：
Web 客户端根据已安装的模型把它们画出来。

## 和 AI 一起开发

Buk 很小，全部是声明，并且由 `forge` 完整检查，很适合交给 AI 编程助手来写——前提是它先读参考，而不是
猜。让 AI 根据一段用平常话写的需求开发一个 Buk：

```
cd "$HOME/ubos-quickstart"
forge new acme.expense
cd acme.expense
cp "$KIT/reference/templates/CLAUDE.md" .        # 读取 AGENTS.md 的工具：复制 templates/AGENTS.md
mkdir -p docs
$EDITOR docs/requirement.md                      # 需求，一条规则一行
```

填好复制过来的文件开头的三项（包名、套件路径、需求文件）。`forge new` 写出的是一份样例：`model/` 里的
样例类、`seed/sample.yaml` 里的样例对象和 `tests/` 里的样例测试；助手会把它们换掉，并改好 `forge.toml`
里的 `version`、`licence` 和 `capabilities`（`reference/00-overview.md` 第 3.1 节列出了哪些要删、哪些要换）。
然后在这个目录里启动 AI 工具，对它说：

> 先读 `$KIT/reference/README.md`，再按 `CLAUDE.md` 的约定，根据 `docs/requirement.md` 开发这个 Buk。

这份约定要求助手：先读参考；复述需求并把没说清的地方一次问完；提出设计并等待确认；每次修改后运行
`forge check` 和 `forge test`；每条业务规则都用一条随包测试证明。`reference/README.md` 是入口：第 00 至
14 章、附录 A（约定的说明）和附录 B（全部关键字，各自链接到解释它的章节）。助手只需要能读
`reference/`、能运行 `forge`，不需要联网。

**中文导读在 `reference/zh/README.zh.md`**：怎样描述需求、AI 会怎样工作、最后能得到什么、各章在哪里。

## 接下来

- `reference/13-recipes.md` 有九个配方、八个完整的 Buk（一级审批的申请单、带冲突检查的预订、两级审批、
  谁能看到哪些数据、部门与经理……），都在 `reference/examples/` 下；
  `reference/12-pitfalls-and-limits.md` 说明哪些地方和直觉不一样；`reference/14-generated-ui.md`
  说明生成的界面是什么样，以及交付前怎样在浏览器里走一遍。

- `examples/rooms/` 是一个完整的 Buk：带逻辑的端口、生命周期、审批流程、角色和测试。
  命令见其中的 `README.md`。它自带访问策略：一旦安装，Server 就不再对 `admin` 开放一切，
  `admin` 在 Web 客户端里将看不到任何类——请为它另起一个新的 Server，并用该 Buk 的角色登录。
- 不带参数运行 `forge` 会列出所有命令；每个命令都支持 `--json`。
- 修改后的 Buk 作为新版本再次安装：提高 `forge.toml` 里的 `version`，然后照上面打包、签名、
  验证、安装（Server 把它称为升级）。内存 Server 停止后不保留任何数据。
- 用 Ctrl-C（或 `kill` 进程）停止 Server。
