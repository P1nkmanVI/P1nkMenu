<p align="center"><img src="images/p1nkmenu/Dueto.png" width="100%" alt="P1nkMenu Dueto · PikmanVI"></p>

<p align="center"><a href="https://t.me/p1nkmanVI"><img src="https://img.shields.io/badge/TELEGRAM-P1nkmanVI-ff1680?style=for-the-badge&amp;logo=telegram&amp;logoColor=white" alt="Abrir Telegram de P1nkmanVI"></a></p>

<p align="center"><a href="https://t.me/p1nkmanVI"><strong>Telegram · P1nkmanVI</strong></a></p>


<p align="center"><strong>Seu menu para o modo história, com a identidade P1nkMenu.</strong></p>

<p align="center"><a href="https://github.com/P1nkmanVI/P1nkMenu/releases/latest"><img src="https://img.shields.io/badge/BAIXAR-P1nkMenu-ff1680?style=for-the-badge&amp;logo=github&amp;logoColor=white" alt="Baixar a versão mais recente"></a></p>

<p align="center"><a href="https://github.com/P1nkmanVI/P1nkMenu/releases/latest"><strong>Baixar a versão mais recente</strong></a> · <a href="#um-passeio-pelo-dueto">Ver o menu</a> · <a href="#guia-das-14-categorias">Categorias</a> · <a href="#comandos-padrão">Controles</a></p>

<p align="center">Windows x64 · Modo história · Teclado e controle</p>

---


<p align="center"><a href="README.md"><b>Português (BR)</b></a>　·　<a href="README.en.md">English</a>　·　<a href="README.zh-CN.md">简体中文</a></p>

# P1nkMenu · Trainer para modo história no Windows

<p align="center"><b>14</b> categorias　 · 　<b>45</b> submenus　 · 　<b>362</b> opções no projeto completo</p>

O P1nkMenu abre em **Jogador**. Use a coluna esquerda para escolher uma categoria e a direita para ajustar as opções. Ao trocar de categoria, o menu lembra onde você parou enquanto estiver aberto.

> [!IMPORTANT]
> **Versão completa.** O código deste repositório compila o mesmo núcleo da versão publicada em **Releases**, com todos os módulos ativos. Para jogar, baixe o zip da versão em Releases e rode `Instalar.ps1`.

## Um passeio pelo Dueto

![P1nkMenu · Dueto](images/p1nkmenu/menu-pt.png)

Toque e solte **L1 / R1** ou **LB / RB** para alternar categorias. O ponto rosa indica uma função ativa na seção. O interruptor indica um estado, a seta simples executa uma ação e o chevron abre uma página.

Procure **carro** em Buscar para ver os resultados. No teclado, digite diretamente. No controle, use o teclado virtual. Uma linha pode aparecer apenas quando existe um alvo válido, como um veículo próximo.

![P1nkMenu · Interface e idiomas](images/p1nkmenu/extras-pt.png)

## Guia das 14 categorias

| # | Categoria | O que você encontra |
| --- | --- | --- |
| 01 | **Jogador** | Cuide da vida e do colete, ajuste fôlego e foco ou abra **Movimento** para configurar o voo. **Curar** aparece quando há vida a recuperar. |
| 02 | **Poderes** | Combine o superpulo com a aterrissagem explosiva. Encontre também o modo Hulk, superforça, onda de choque, campo de força e caminhada sobre a água. |
| 03 | **Troll & Caos** | Ative uma invasão alienígena ou chuva de meteoros. Em **Alcance e limites**, ajuste a área dos eventos. Experimente um efeito por vez. |
| 04 | **Armas** | Organize conjuntos de equipamento, inventário e munição. **Efeitos especiais** também pode ser aberto por Poderes. |
| 05 | **Veículos** | Crie um veículo, personalize a aparência e ajuste o desempenho em páginas separadas. **Meus veículos** reúne as opções da garagem. |
| 06 | **Personagem** | Troque de protagonista, experimente personagens e animais ou ajuste roupas, corpo, danças e gestos. Leia os avisos antes de alterar o guarda-roupa. |
| 07 | **Pessoas** | Encontre NPCs próximos, gerencie guarda-costas e escolha modelos, quantidade e ações para personagens salvos. |
| 08 | **Mundo** | Ajuste clima e relógio, congele o horário ou altere o trânsito. Interiores, mapas, objetos e indicadores ficam na mesma seção. |
| 09 | **Polícia** | Consulte as opções de procurado e suspeita. Limpar um nível existente e bloquear mudanças futuras são controles separados. |
| 10 | **Teleporte** | Use um marcador do mapa, o objetivo da missão, coordenadas ou posições salvas. Volte à posição anterior pelo mesmo menu. |
| 11 | **Progresso** | Reúne dinheiro, atributos, treino, consumíveis, relacionamento e perfis dos protagonistas. Faça um backup antes de testar mudanças persistentes. |
| 12 | **História** | Acesse as opções de missão, checkpoint e cenas. Os controles de abertura dependem do iniciador utilizado. |
| 13 | **Câmera** | Experimente câmera livre, campo de visão e primeira pessoa. Oculte a interface para fotografar e restaure os indicadores ao terminar. |
| 14 | **Menu** | Escolha idioma, canto da tela, tamanho, opacidade e comandos. **Todos os valores** reúne os ajustes numéricos das categorias. |

## Comandos padrão

| Ação | Teclado | Xbox | PlayStation |
| --- | --- | --- | --- |
| Abrir ou fechar | F8 | RB + ← | R1 + ← |
| Mover | ↑ ↓ | ↑ ↓ | ↑ ↓ |
| Selecionar | → / Enter | A | ✕ |
| Voltar | ← / Backspace | B | ◯ |
| Trocar de categoria | Pela lateral | LB / RB | L1 / R1 |

Na busca com controle, use **X / □** para apagar, **Y / △** para espaço e os botões superiores para trocar o resultado. No teclado, **Enter** executa o resultado e **Esc** cancela a busca.

## Interface e idiomas

O painel mede **424 × 562 px** em 1080p e acompanha a altura da tela. A legenda muda com o último dispositivo utilizado. Há português do Brasil, inglês, espanhol, francês, italiano, russo, turco, ucraniano e chinês simplificado ou tradicional.

## Desenvolvimento

Na pasta que contém Cargo.toml, use Rust estável com suporte à edição 2024 e uma cadeia de compilação Windows x64.

~~~powershell
cargo test --release --locked
cargo build --release --locked
~~~

A pasta **core** contém a interface e as funções. **loader** contém o carregador e **translations** reúne os idiomas. `core/data/1.0.2.1` traz os valores técnicos completos (public.tsv e private.tsv). Os catálogos de nomes (veículos, pessoas, objetos) ficam na pasta `dados` do zip em Releases, não neste repositório.

## Antes de testar

Use apenas no modo história. Faça uma cópia do save antes de alterar garagem, guarda-roupa, missões ou progresso. Para relatar um problema, indique a versão, o dispositivo e o caminho no menu. Remova informações pessoais de qualquer registro.

## Autoria e licença

**P1nkMenu · PikmanVI**  
**worldsmith by worldsmithh** and the worldsmith contributors · Original banner and logo art by **Cavs**.  
Translations · GCSC666, sysrootix, KingAlcatraz. Research tools · [openrage](https://github.com/ragetools/openrage) (MIT), community index and native databases.  
[GPL-3.0-or-later](LICENSE) · [NOTICE.md](NOTICE.md) · [GitHub](https://github.com/P1nkmanVI/P1nkMenu)
