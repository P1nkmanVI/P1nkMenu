<p align="center"><img src="images/p1nkmenu/Dueto.png" width="100%" alt="P1nkMenu Dueto · PikmanVI"></p>

<p align="center"><a href="README.md"><b>Português (BR)</b></a>　·　<a href="README.en.md">English</a>　·　<a href="README.zh-CN.md">简体中文</a></p>

# P1nkMenu · 适用于 Windows 的单人剧情模式辅助菜单

<p align="center"><b>14</b> 个分类　 · 　<b>45</b> 个子菜单　 · 　<b>362</b> 项功能（完整项目）</p>

P1nkMenu 默认打开**玩家**页面。左侧选择分类，右侧调整选项。菜单开启期间，切换分类会保留上次选择的位置。

> [!IMPORTANT]
> **完整版本。** 本仓库的源代码可编译出与 **Releases** 中相同的核心，所有模块均已启用。如需使用，请下载 Releases 中的压缩包并运行 `Instalar.ps1`。

## 认识 Dueto

![P1nkMenu · Dueto](images/p1nkmenu/menu-zh.png)

轻按并松开 **L1 / R1** 或 **LB / RB** 切换分类。粉色圆点表示该分类中有已开启的功能。开关显示状态，箭头执行操作，尖括号进入子页面。

在搜索中输入“载具”查找相关选项。键盘可直接输入，手柄使用屏幕键盘。某些功能只在特定条件下出现，例如附近有载具时。

![P1nkMenu · 界面与语言](images/p1nkmenu/extras-zh.png)

## 全部 14 个分类

| # | 分类 | 功能说明 |
| --- | --- | --- |
| 01 | **玩家** | 管理生命值、护甲、体力与专注值。进入移动子菜单调整飞行参数。受伤后才会显示治疗选项。 |
| 02 | **超能力** | 将超级跳跃与爆炸着陆组合使用。还可以体验浩克模式、超级力量、冲击波、力场与水上行走。 |
| 03 | **恶搞与混乱** | 体验外星人入侵或流星雨，并在范围和限制中调整事件半径。建议一次测试一种效果。 |
| 04 | **武器** | 管理装备预设、物品栏和弹药。特殊效果也可以从超能力分类进入。 |
| 05 | **载具** | 生成载具，在不同页面调整外观与性能。我的载具收录车库相关功能。 |
| 06 | **角色** | 切换主角，体验其他角色或动物，调整服饰、体型、舞蹈与动作。更改衣柜前请先阅读提示。 |
| 07 | **人物** | 查找附近的非玩家角色，管理保镖，并为保存的人物选择模型、数量和动作。 |
| 08 | **世界** | 调整天气与时间、冻结时钟或改变交通密度。室内场景、地图、物件和标记也在这里。 |
| 09 | **警察** | 管理通缉与嫌疑等级。清除当前等级和锁定后续变化是两个独立操作。 |
| 10 | **传送** | 前往地图标记、任务目标、指定坐标或已保存的位置。也可以从此页返回上一个位置。 |
| 11 | **进度** | 集中管理金钱、属性、训练、消耗品、关系与主角档案。尝试永久更改前请备份存档。 |
| 12 | **剧情** | 查看任务、检查点和过场动画选项。开场相关功能取决于启动器。 |
| 13 | **相机** | 体验自由相机、视野和第一人称。拍摄时可隐藏界面，结束后再恢复指示器。 |
| 14 | **菜单** | 选择语言、屏幕位置、大小、透明度和按键。所有数值页面汇总各分类中的数值设置。 |

## 默认按键

| 操作 | 键盘 | Xbox | PlayStation |
| --- | --- | --- | --- |
| 打开或关闭 | F8 | RB + ← | R1 + ← |
| 移动 | ↑ ↓ | ↑ ↓ | ↑ ↓ |
| 选择 | → / Enter | A | ✕ |
| 返回 | ← / Backspace | B | ◯ |
| 切换分类 | 侧边栏 | LB / RB | L1 / R1 |

使用手柄搜索时，按 **X / □** 删除，按 **Y / △** 输入空格，使用肩键切换结果。使用键盘时，按 **Enter** 执行，按 **Esc** 取消。

## 界面与语言

在 1080p 下，面板大小为 **424 × 562 像素**，并随屏幕高度缩放。按键提示根据最近使用的输入设备自动更新。支持巴西葡萄牙语、英语、西班牙语、法语、意大利语、俄语、土耳其语、乌克兰语以及简体和繁体中文。

## 开发说明

在包含 Cargo.toml 的目录中，使用支持 2024 版的稳定版 Rust 和 Windows x64 工具链。

~~~powershell
cargo test --release --locked
cargo build --release --locked
~~~

**core** 包含菜单与功能代码，**loader** 包含加载器，**translations** 包含语言文件。`core/data/1.0.2.1` 包含完整的技术参数（public.tsv 与 private.tsv）。名称目录（车辆、人物、物品）位于 Releases 压缩包的 `dados` 文件夹中，不在本仓库内。

## 测试前须知

仅限单人模式。修改车库、衣柜、任务或进度前，请先备份存档。反馈问题时请提供版本、设备和菜单路径，并删除日志中的个人信息。

## 作者与许可

**P1nkMenu · PikmanVI**  
**worldsmith by worldsmithh** and the worldsmith contributors · Original banner and logo art by **Cavs**.  
Translations · GCSC666, sysrootix, KingAlcatraz. Research tools · [openrage](https://github.com/ragetools/openrage) (MIT), community index and native databases.  
[GPL-3.0-or-later](LICENSE) · [NOTICE.md](NOTICE.md) · [GitHub](https://github.com/P1nkmanVI/P1nkMenu)
