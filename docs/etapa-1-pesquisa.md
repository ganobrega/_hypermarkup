# Etapa 1 — Pesquisa e definição arquitetural

Status: **aguardando aprovação**. Nenhum código foi escrito.
Data: 2026-12-18.

Princípio que guia todas as decisões abaixo: **o HTML é o produto, não um artefato gerado.** Toda proposta foi testada contra a pergunta: "isso cria uma segunda representação do HTML?". Se cria, foi rejeitada ou isolada como ferramenta auxiliar.

---

## 0. Ponto de partida: o que já existe aqui

Antes de olhar para fora, vale registrar o que já foi construído nesta pasta, porque muda as decisões.

| Projeto | O que faz | Lição |
|---|---|---|
| `../hashi/hashi-html` (Rust, ~300 linhas, zero dependências) | Preenche `<!-- html-include: x.html -->…<!-- /html-include -->` **no próprio arquivo**, de forma idempotente, com `--check` para CI | A edição por marcadores no lugar já funciona e é pequena. Os limites conhecidos estão no README: não entende `<script>`/`<pre>`, não tem regiões nomeadas, não tem proteção contra concorrência |
| `../ganobrega.github.io/tools/html-include` (Go, ~250 linhas + testes) | Porta da mesma ideia para Go, rodando com `go run` dentro do repo do site | O site **trocou Rust por Go** para as próprias ferramentas. O motivo dessa troca é a evidência mais forte para a decisão de linguagem (seção 3) |
| `mise.toml` do site | `miniserve` como servidor, `lychee` para links | O fluxo atual não tem live reload: é isso que o hashi-v2 acrescenta |

O hashi-v2 **não começa do zero**. Ele generaliza o `html-include`: de "copiar um arquivo entre marcadores" para "um motor de regiões nomeadas, editáveis por humanos, ferramentas e agentes, com servidor e live reload".

---

## 1. Tecnologias existentes com conceitos semelhantes

| Tecnologia | Mecanismo | Gera outro HTML? | O que aproveitar | O que rejeitar |
|---|---|---|---|---|
| **Server Side Includes** (Apache `mod_include`, nginx `ssi`) | `<!--#include virtual="/nav.html" -->` resolvido pelo servidor a cada requisição | Sim, na resposta HTTP. O arquivo no disco não é o que o navegador vê | Diretivas dentro de comentários HTML, e o arquivo continua sendo HTML válido | A dependência de servidor. Não abre direto no navegador (critério de sucesso 1) |
| **Dreamweaver Templates e Library Items** (Adobe, anos 2000) | `<!-- InstanceBeginEditable name="conteudo" -->` e `<!-- #BeginLibraryItem "/Library/nav.lbi" -->`. O editor reescreve **os próprios arquivos** quando o template muda | Não. O HTML publicado é o arquivo editado | **É o precedente mais próximo.** Regiões nomeadas em comentários, atualização em lote no lugar, sem `dist/`. Funcionou em produção por cerca de 15 anos | A dependência de uma IDE proprietária e o template "pai" como fonte da verdade |
| **sniplicity** (Dave Balmer, JS, MIT, 2016–2017; existe uma porta em Python, `sniplicity_py`) | `<!-- set -->`, `<!-- if -->`, `<!-- cut/paste -->`, `<!-- copy nav -->…<!-- end -->`, `<!-- include -->`, variáveis `--title--` | **Sim.** Lê `-i in` e grava em `-o out`, com modo `--watch` | A sintaxe mínima em comentários. O `copy … end` é, na prática, uma região nomeada | O fluxo `in → out`, as variáveis e os condicionais. Isso é um template engine em comentários, ou seja, o caminho até o "Hugo com outro nome" |
| **cog** (Ned Batchelder, Python) | Gera texto entre `[[[cog … ]]]` e `[[[end]]]` **no próprio arquivo**, com `--check` | Não | O modelo idempotente no lugar com verificação em CI, igual ao `hashi-html` | Código executável dentro do comentário |
| **markdown-magic, embedme, mdsh** | Blocos entre comentários sincronizados no próprio arquivo | Não | Confirmam que o padrão "região sincronizada no lugar" é consolidado | — |
| **11ty WebC, Enhance, Lit SSR** | Web Components renderizados no build ou no servidor | Sim | O uso de Declarative Shadow DOM como alvo | A compilação |
| **LiveReload** (protocolo e `livereload.js`) | WebSocket. CSS trocado sem recarregar a página, HTML recarrega | — | **A troca de CSS sem reload** e o protocolo simples | Plugin de navegador e protocolo legado |
| **BrowserSync, live-server** | Servidor que injeta um script no HTML servido e notifica por WebSocket | Injeta uma tag na resposta | A injeção de script **apenas em desenvolvimento** é o padrão de mercado | Proxy, sincronização de cliques e scroll (fora de escopo) |
| **Vite HMR** | Hot update por módulo | — | A ideia de atualizar só o que mudou | O grafo de módulos e o bundler |

**Conclusão:** a combinação "regiões nomeadas em comentários, edição no lugar, sem build" tem precedente sólido (Dreamweaver, cog, `hashi-html`). O que é novo aqui é juntar isso com **live reload por região** e com **uma API para agentes de IA**. Nenhuma ferramenta pronta faz isso. As peças de baixo nível, porém, já existem e devem ser reaproveitadas.

### Sobre o sniplicity

Ele é muito alinhado na **sintaxe** e no espírito (comentários, nada de template engine "pesado"), mas diverge no ponto central: ele **gera** a saída em outro diretório. A ideia útil dele que entra no hashi-v2 é o `copy nav … end`, reinterpretado como **região sincronizada no lugar** (seção 6.3): o bloco é copiado para dentro dos próprios arquivos, como já faz o `hashi-html`. `set`, `if`, `global` e `--var--` ficam **explicitamente fora**: são o primeiro passo para virar um SSG.

---

## 2. Projetos open source de referência

| Peça | Rust | Go | Uso |
|---|---|---|---|
| Lexer HTML que preserva os bytes | `lol_html` (Cloudflare, reescrita em streaming: o que não é tocado passa byte a byte) | `golang.org/x/net/html` `Tokenizer.Raw()`; `tdewolff/parse/v2/html` (lexer que expõe os bytes crus) | Referência. Provavelmente um lexer próprio e pequeno é suficiente (ver 5.2) |
| Parser DOM (só para validar, nunca para gravar) | `html5ever`, `tl` | `x/net/html` `Parse` | Validação opcional e testes |
| File watcher | `notify` + `notify-debouncer-full` | `fsnotify` | Live Engine |
| HTTP e SSE | `axum`/`hyper` (tokio) ou `tiny_http` | `net/http` da stdlib (SSE é um `Flusher`) | Dev Server |
| Escrita atômica | `tempfile::persist` | `os.CreateTemp` + `os.Rename` (stdlib) | Editing Engine |
| MCP | SDK oficial `rmcp` | SDK oficial `modelcontextprotocol/go-sdk` | AI Integration (Etapa 6) |
| Diff para dry-run | `similar` | `go-difflib` ou `diff` externo | Dry run |
| Ferramentas de referência | `miniserve` (já em uso) | `caddy` (`file_server`) | Comportamento esperado de servidor estático |

---

## 3. Rust vs Go

### 3.1 Comparação pelos critérios do projeto

| Critério | Peso | Rust | Go | Vantagem |
|---|---|---|---|---|
| File I/O | Alta | Excelente; `&[u8]` e `Vec<u8>` deixam "bytes, não texto" explícito | Excelente; `[]byte` na stdlib | Empate |
| File watcher | Alta | `notify` é maduro, com debouncer separado | `fsnotify` é maduro; debounce é ~20 linhas com `time.Timer` | Empate |
| Servidor HTTP e SSE | Alta | Exige tokio + axum (dezenas de crates) ou um servidor escrito à mão | **stdlib**: `net/http`, `http.FileServer`, SSE nativo | **Go** |
| Parsing HTML com preservação | Alta | `lol_html` é a melhor peça das duas linguagens | `Tokenizer.Raw()` atende; o lexer próprio é trivial nas duas | Rust, leve |
| Preservação de bytes | **Crítica** | O sistema de tipos ajuda a modelar `Span` e a impedir o uso de `String` por engano | Disciplina e testes resolvem; `[]byte` não força UTF-8 | Empate (a garantia vem dos **testes de invariância**, não da linguagem) |
| Concorrência (watcher + servidor + clientes SSE) | Alta | async/tokio poderoso, mas com custo de complexidade | goroutines e canais são o caso de uso canônico | **Go** |
| Memória | Média | Menor | Pequena o bastante (GC irrelevante nesta escala) | Rust, irrelevante |
| Inicialização | Alta | ~1 ms | ~5 ms | Empate prático |
| Distribuição CLI | Alta | Binário único; cross-compile exige toolchains | Binário único; `GOOS=… go build`; `go run` sem instalar | **Go** |
| Manutenção | Alta | Compilação lenta, mais cerimônia, ótimo refactoring | Compilação instantânea, código uniforme, fácil para agentes | **Go** |
| Integração com IA | Alta | `rmcp` oficial | `go-sdk` oficial; agentes escrevem Go idiomático com menos erros | Leve vantagem Go |

### 3.2 Evidência local

- O hashi v1 foi escrito em Rust **sem dependências** por escolha. Mantida essa regra, o servidor HTTP e o SSE teriam de ser escritos à mão em Rust. Em Go eles vêm na stdlib.
- O site migrou o `html-include` de Rust para Go. **Preciso saber o motivo** (veja a decisão D1): se foi "`go run` sem etapa de instalação", "mais simples de manter" ou "compilação lenta", esses motivos se aplicam com mais força ao hashi-v2.

### 3.3 Recomendação

**Go.** Não por velocidade, e sim porque as três partes de maior peso que não envolvem bytes (servidor, SSE, concorrência do watcher) saem da stdlib, a única dependência externa obrigatória seria o `fsnotify`, e o próprio histórico do projeto já caminhou nessa direção. A parte crítica (preservação de bytes) é um lexer de poucas centenas de linhas que fica igualmente seguro nas duas linguagens se for coberto por testes de propriedade e fuzzing (Go tem `go test -fuzz` nativo).

Rust continua viável. Seria a escolha se o projeto quisesse **reescrever** HTML em streaming (onde `lol_html` brilha), mas a proposta aqui é justamente **não** reescrever.

---

## 4. Arquitetura mínima

Um único binário (`hashi`) e um único módulo Go, com pacotes internos que correspondem aos módulos conceituais do brief. Nada de microserviços nem de múltiplos executáveis.

```
hashi-v2/
├── cmd/hashi/            # CLI: parsing de flags, saída humana ou --json
├── internal/
│   ├── scan/             # HTML Analyzer: lexer → []Token{Kind, Start, End}; acha comentários,
│   │                     #   marcadores e custom elements; sabe onde <!-- não é comentário
│   ├── region/           # Modelo: Region{ID, OpenSpan, InnerSpan, CloseSpan}, validação
│   ├── edit/             # Editing Engine: Replace/Insert/Delete por span, precondição de hash,
│   │                     #   escrita atômica, dry-run (diff), journal de undo
│   ├── project/          # Core: raiz do projeto, descoberta de páginas, ignores
│   ├── serve/            # Dev Server: net/http, rotas, injeção do cliente live (só em dev)
│   ├── live/             # Live Engine: fsnotify + debounce → eventos → hub SSE
│   └── agent/            # AI Integration: operações estruturadas (JSON); MCP depois
├── client/live.js        # ~100 linhas: SSE, troca de CSS, reload, hot update de região
├── examples/site/        # Site de demonstração (header/footer/nav em Web Components)
└── docs/
```

Fluxo de dependências, sempre em uma direção: `scan → region → edit → agent`, e `project → serve ← live`. O `serve` **não** depende de `edit`: o servidor nunca grava arquivos.

### CLI proposta (interface tanto para humanos quanto para agentes)

```
hashi regions [PATH…]                 # lista regiões (id, arquivo, linhas, hash)
hashi get FILE#id                     # imprime o conteúdo interno da região
hashi set FILE#id [--from F|-]        # substitui; --expect HASH; --dry-run mostra o diff
hashi check [PATH…]                   # valida marcadores; exit 1 em erro (CI e pre-commit)
hashi sync [--check]                  # regiões sincronizadas (seção 6.3), sucessor do html-include
hashi undo [N]                        # desfaz pelo journal
hashi serve [--port 8000]             # servidor + live reload
```

Toda saída pode ser pedida em `--json`. Esse é o contrato que a Etapa 6 envolve em MCP.

---

## 5. Estratégia de preservação dos bytes

### 5.1 Regra de ouro

> O arquivo é lido como `[]byte` e **nunca** é decodificado, normalizado nem re-serializado. Uma edição é um *splice*: `saída = original[:a] + novo + original[b:]`.

Nenhum parser DOM participa da escrita. Assim BOM, CRLF, tabs, espaços finais, entidades, atributos sem aspas e HTML inválido fora da região sobrevivem por construção.

### 5.2 Lexer em vez de parser

Para achar regiões basta um lexer que conheça **apenas** os contextos onde `<!--` **não** abre um comentário:

- conteúdo de `<script>` e `<style>` (raw text);
- conteúdo de `<textarea>` e `<title>` (escapable raw text);
- valores de atributo.

Um marcador encontrado dentro de `<pre>` é válido (lá é comentário de verdade), mas gera um aviso. Isso corrige a limitação documentada no `hashi-html` ("markers inside `<script>`… are treated like any other"). O lexer devolve offsets em bytes. A conversão para linha e coluna é feita só para mensagens de erro.

### 5.3 Sintaxe dos marcadores (proposta, a aprovar)

```html
<!-- @region header -->
<header>…</header>
<!-- @end header -->
```

- É mais curta que `@region:header:start` / `@region:header:end` e repete o id no fechamento, o que permite validar o pareamento.
- Atributos opcionais ficam depois do id: `<!-- @region nav sync="partials/nav.html" -->` (seção 6.3).
- O id segue `[a-z0-9][a-z0-9-]*` e é único por arquivo.
- O conteúdo interno da região começa no byte seguinte a `-->` e termina no byte anterior a `<!-- @end`. Assim a indentação e as quebras de linha ao redor dos marcadores pertencem à região, de modo previsível.

Se você preferir manter exatamente a sintaxe do brief (`@region:header:start`), o lexer aceita as duas. É uma decisão de estilo (D2), não técnica.

### 5.4 Validação (`hashi check`)

São erros: região sem fechamento, fechamento sem abertura, id duplicado no arquivo, regiões que se cruzam (`a` abre, `b` abre, `a` fecha), marcador em contexto raw text. Aninhamento estrito (`b` inteiramente dentro de `a`) é **permitido para leitura**. Editar a região externa substitui a interna; o comando avisa quando isso acontece.

### 5.5 Integridade da escrita

1. **Precondição otimista:** toda edição carrega o `sha256` do arquivo (ou da região) que o editor viu, como um `If-Match` do HTTP. Se o arquivo mudou no disco, a edição falha com conflito e nada é gravado. Isso protege contra a corrida "agente × humano no editor".
2. **Escrita atômica:** arquivo temporário no **mesmo diretório**, `fsync`, `rename`, preservando permissões. O leitor vê ou a versão antiga ou a nova, nunca metade.
3. **Pós-validação:** depois do splice o arquivo é re-escaneado em memória **antes** do rename. Se surgir um marcador quebrado, a edição é abortada.
4. **Invariante verificada em teste e em runtime:** `novo[:a] == original[:a]` e `novo[len(novo)-(len(original)-b):] == original[b:]`.
5. **Journal:** `.hashi/journal/` guarda o conteúdo anterior de cada região editada, junto com os hashes de antes e depois. Isso permite `undo` e auditoria. A pasta é ignorada pelo Git e não contém HTML publicável.
6. **Dry run:** `--dry-run` imprime um diff unificado e não grava nada.
7. **Git:** como só os bytes da região mudam, os diffs no Git ficam mínimos. Por isso o `check` serve bem de hook de pre-commit.

### 5.6 Testes que garantem isso

Tabelas de casos (CRLF, BOM, tabs, Latin-1, marcadores dentro de `<script>`, arquivo sem newline final), testes de propriedade (para N edições aleatórias, os bytes fora dos spans são idênticos) e `go test -fuzz` no lexer, com a propriedade "nunca panic; spans sempre dentro dos limites e ordenados".

---

## 6. Estratégia para Web Components

### 6.1 O dilema central

Um `<site-header></site-header>` vazio, preenchido por JavaScript, elimina a repetição, mas a página **sem JS** não tem cabeçalho nem navegação. Isso afeta SEO, leitores de tela no primeiro paint, crawlers sem JS e causa *layout shift*. Ou seja, enfraquece o critério 1 ("abrir direto no navegador" pressupõe conteúdo real no arquivo).

### 6.2 Proposta: dois padrões, cada um no seu lugar

| Padrão | Quando usar | Como |
|---|---|---|
| **A. Enhancement em Light DOM** (padrão para estrutura) | Header, footer, nav: conteúdo que precisa existir sem JS | O HTML real fica **dentro** da tag: `<site-header><header><nav>…</nav></header></site-header>`. O componente só acrescenta comportamento (menu mobile, `aria-current` na página ativa, foco). O CSS global se aplica normalmente e os landmarks (`<header>`, `<nav>`) ficam no documento |
| **B. Componente autocontido em Shadow DOM** | Widgets interativos com estilo próprio (busca, carrossel, player, toggle de tema) | `attachShadow`, `<template>`, `<slot>` para o conteúdo do autor. Isolamento de estilo onde ele de fato ajuda |

Para a escolha entre Light e Shadow DOM, a regra prática é: **Shadow DOM quando o isolamento é o objetivo; Light DOM quando o conteúdo é do documento.** Declarative Shadow DOM (`<template shadowrootmode="open">`) fica documentado como opção para quem quer Shadow DOM sem JS, mas não é o padrão, porque duplica o markup do shadow em cada página.

### 6.3 O padrão A reintroduz a repetição: a ferramenta resolve no lugar

Com o padrão A, o markup do header existe em todas as páginas. Isso é **repetição intencional**, no espírito da seção 4 do brief, com o cuidado de que ela seja mantida pela ferramenta:

```html
<site-header>
  <!-- @region header sync="partials/header.html" -->
  <header>…</header>
  <!-- @end header -->
</site-header>
```

`hashi sync` copia `partials/header.html` para dentro de todas as regiões `sync=` **nos próprios arquivos**, como o `html-include` e o Library Item do Dreamweaver já fazem. Não existe `dist/`. O arquivo no disco é o que é servido. O `sync --check` falha no CI se alguma página estiver desatualizada.

Isso **não** é include no sentido do brief (seção 2.2): não há resolução em tempo de servir nem placeholder vazio. É **edição em lote** de regiões com o mesmo conteúdo, ou seja, o "mecanismo auxiliar de edição em lote" que a seção 4 do brief permite. Limites deliberados: sem variáveis, sem condicionais, sem aninhamento de `sync`. O `{{root}}` do v1 só sobrevive se for indispensável para sites servidos em subpasta (decisão D6).

### 6.4 Carregamento

- Módulos ES nativos (`<script type="module" src="/components/index.js">`), um arquivo por componente e `customElements.define` guardado por `customElements.get`.
- Import maps só se aparecerem dependências de terceiros (o vendoring sha256 do `hashi-vendors` continua válido).
- `:not(:defined)` no CSS evita o flash de componentes ainda não registrados do padrão B.
- Acessibilidade: o padrão A herda a semântica nativa. No padrão B, `delegatesFocus`, roles e ARIA ficam no host quando necessário. Testes com axe e leitura manual por teclado entram na Etapa 3.

---

## 7. Estratégia de Live Editing

### 7.1 Transporte: SSE

O fluxo é unidirecional (servidor → navegador), então SSE basta: o `EventSource` reconecta sozinho e o lado do servidor é stdlib pura. WebSocket só se justificaria com comandos do navegador para o servidor, o que está fora do escopo.

### 7.2 Entrega do cliente

Na resposta HTTP de páginas HTML, **só no `hashi serve`**, o servidor acrescenta `<script type="module" src="/__hashi/live.js"></script>` antes de `</body>` (ou ao fim, se não houver `</body>`). O arquivo no disco não muda e produção não recebe nada.

Essa é a única transformação de conteúdo que o servidor faz, e ela entra explicitamente como decisão (D5), porque toca a regra "o servidor não gera versão alternativa". Alternativas avaliadas:

- (a) o autor coloca a tag manualmente, o que polui a produção;
- (b) uma extensão de navegador, que é fricção demais;
- (c) um Service Worker que injeta a tag, o que é mais complexo e ainda é uma injeção.

A injeção é o padrão do BrowserSync e do live-server, e pode ser desligada com `--no-live`.

### 7.3 Eventos por tipo de mudança

| Mudou | Ação no navegador |
|---|---|
| `.css` | Troca o `href` do `<link>` com `?t=` (sem reload; o estado é preservado) |
| `.html` da página atual, com regiões | **Hot update de região:** o servidor compara as regiões antigas e novas e envia `{id, html}` só das que mudaram. O cliente acha os comentários `@region id`/`@end id` no DOM com um `TreeWalker(SHOW_COMMENT)` (comentários sobrevivem no DOM) e troca os nós entre eles |
| `.html` fora de regiões, `<head>`, ou falha no hot update | Reload completo (fallback seguro) |
| `.js` / componentes | Reload completo (`customElements.define` não pode ser redefinido) |
| Outras páginas | Nada |

O MVP entrega **apenas** a troca de CSS e o reload completo. O hot update de região é o primeiro incremento depois do MVP, e o desenho acima garante que ele cabe sem refatoração.

### 7.4 Watcher

O watcher observa **diretórios**, não arquivos, porque editores salvam via `rename` e o inode muda. Ele tem debounce de cerca de 75 ms por caminho e ignora `.git`, `.hashi`, `node_modules` e arquivos temporários de editores (`*.swp`, `*~`, `4913`). As edições feitas pelo próprio hashi passam pelo mesmo caminho, então o navegador as vê como qualquer outra mudança.

---

## 8. Riscos e limitações

| Risco | Impacto | Mitigação |
|---|---|---|
| Formatadores (Prettier, extensões de editor) movem ou reformatam marcadores | Regiões quebradas | `hashi check` como pre-commit; documentar como excluir `.html` do formatador ou usar `<!-- prettier-ignore -->` |
| Marcador dentro de `<script>`/`<template>`/atributo | Falsos positivos | Lexer consciente de contexto (5.2) com testes dedicados |
| Edição concorrente: o buffer do editor fica com o conteúdo antigo depois de uma edição do agente | O humano sobrescreve sem perceber | Precondição de hash protege o lado do hashi; o lado do editor depende do "file changed on disk" do próprio editor. Documentar |
| Web Components sem JS e SEO | Conteúdo invisível | Padrão A como regra para estrutura (6.2) |
| Injeção do script de live reload | Tensão filosófica | Só em dev, desligável, documentada (D5) |
| WSL2: inotify não funciona em `/mnt/c/...` | Watcher mudo | Detectar e cair para polling, com aviso. O projeto já fica em `~/Projects` (ext4), onde funciona |
| Encodings que não são UTF-8 | Ids corrompidos | Marcadores são ASCII e o splice é em bytes. Nada a decodificar |
| **Scope creep até virar um SSG** | Perda do diferencial | Lista de "nunca" no README: variáveis, condicionais, loops, markdown → HTML, `dist/`. Toda feature nova responde à pergunta do topo deste documento |
| Hot update de região quebra o estado de componentes dentro da região | Comportamento inconsistente | Fallback para reload quando a região contém custom elements do padrão B |
| Duas ferramentas no mesmo site (`html-include` Go e `hashi sync`) | Confusão | `hashi sync` lê os marcadores `html-include` antigos (modo de compatibilidade) e oferece migração |

---

## 9. Proposta de MVP

**Objetivo:** provar o ciclo completo, "editar uma região, ver o arquivo intacto fora dela e o navegador atualizar", no próprio `ganobrega.github.io`.

| Incremento | Etapa | Entrega | Critério de aceitação |
|---|---|---|---|
| M1 | 2 | `scan`, `region`, `edit` + `hashi regions/get/set/check` com `--json`, `--dry-run`, `--expect` | 100% dos testes de invariância de bytes passam; fuzz do lexer roda 5 min sem falha; o site real passa em `check` |
| M2 | 3 | `examples/site` com header, footer e nav no padrão A e um widget no padrão B | Funciona com JS desligado (A); navegação por teclado; axe sem violações graves |
| M3 | 4 | `hashi serve`: arquivos estáticos, `index.html` para diretórios, 404 próprio, MIME correto, sem cache | Serve o site exatamente como o `miniserve` serve hoje (comparação byte a byte das respostas, fora a tag injetada) |
| M4 | 5 | Watcher + SSE + `live.js`: CSS sem reload, HTML/JS com reload | Salvar um arquivo atualiza o navegador em menos de 300 ms; `hashi set` também dispara |
| M5 | 5/6 | `hashi sync` (substitui o `html-include`) + hot update de região | `sync --check` equivalente ao `html-include:check` no site |

Fora do MVP: MCP (Etapa 6, sobre o contrato `--json` já existente), `undo` com journal completo, polling de fallback, Declarative Shadow DOM, benchmarks.

Cada incremento terá o próprio documento curto (objetivo, decisões, alternativas, estrutura, aceitação, testes, riscos), seguindo a seção 11 do brief.

---

## 10. Decisões que precisam de aprovação

| # | Decisão | Recomendação |
|---|---|---|
| **D1** | Linguagem | **Go**. Antes de fechar: por que o `html-include` saiu de Rust para Go? |
| **D2** | Sintaxe dos marcadores | `<!-- @region id -->` … `<!-- @end id -->`, aceitando também `@region:id:start/end` |
| **D3** | Relação com o hashi v1 | O hashi-v2 é um binário novo e independente; o `hashi-html` e o `html-include` do site são substituídos por `hashi sync` (com modo de compatibilidade). O `hashi-vendors` continua separado |
| **D4** | Web Components | Padrão A (Light DOM + HTML real na página + `sync`) para estrutura; padrão B (Shadow DOM) só para widgets |
| **D5** | Cliente de live reload | Injeção da tag `<script>` só em `hashi serve`, desligável |
| **D6** | `{{root}}` em regiões `sync` | Remover e usar caminhos absolutos (`/assets/...`); manter só se o site precisar funcionar sob prefixo (o `mise pages` sugere que sim) |
| **D7** | Transporte | SSE |
| **D8** | Interface para IA | CLI com `--json` primeiro; MCP na Etapa 6 sobre o mesmo contrato |
| **D9** | Licença | ✅ **Decidido: MIT** (`LICENSE` na raiz) |

Depois da aprovação, a próxima entrega é o documento da **Etapa 2 (M1)**, ainda sem código, seguido da implementação.

---

## 11. Adendo (mesmo dia): proposta _hypermarkup, 100% Rust

Depois desta análise, a direção sugerida passou a ser: **_hypermarkup**, inspirado no sniplicity e no _hyperscript, escrito 100% em Rust. Isso **substitui a recomendação Go da D1** (que passa a ser Rust) e pede uma nova decisão de sintaxe.

### 11.1 O paralelo com o _hyperscript

| | _hyperscript | _hypermarkup (proposta) |
|---|---|---|
| Onde mora | No atributo `_="on click toggle .open"` | No comentário `<!-- copy nav from partials/nav.html -->` |
| Estilo | Frases legíveis, quase inglês | Frases legíveis, quase inglês (como o `copy`, o `cut`/`paste` e o `include` do sniplicity) |
| Princípio | *Locality of behaviour*: o comportamento fica junto do elemento | *Locality of markup*: a instrução fica junto do conteúdo que ela mantém |
| Quando roda | No navegador, em runtime | Na ferramenta, **no lugar**, gravando no próprio arquivo |

### 11.2 Ponto de atenção: o sniplicity gera `out/`

A sintaxe do sniplicity se mantém, com a semântica alterada para **edição no lugar**: o comentário-diretiva **fica no arquivo** e o resultado é escrito logo abaixo dele, até o `end`. Rodar de novo não muda nada (idempotente).

```html
<!-- copy nav from partials/nav.html -->
<nav>…conteúdo real, servido como está…</nav>
<!-- end nav -->
```

| Diretiva do sniplicity | No _hypermarkup | Por quê |
|---|---|---|
| `copy X … end`, `include file` | ✅ Viram regiões sincronizadas no lugar | Já é o que o `hashi-html` faz |
| `cut X … end` / `paste X` | ✅ Viável: `paste` vira região `<!-- paste X -->…<!-- end X -->` preenchida no lugar | Mesma mecânica |
| `set`, `global`, `--title--` | ⚠️ **Não como no sniplicity**: substituir `--title--` destrói o placeholder no arquivo, e a próxima execução não o encontra mais | Só funciona se o valor também ficar numa região: `<!-- title -->Olá<!-- end title -->` |
| `if` / `if !x` | ❌ Fora | Remove conteúdo do arquivo de forma irreversível, ou exige um `out/`. É o primeiro passo para virar um SSG |

### 11.3 Rust, refeito

Com Rust, a regra "sem dependências" do hashi v1 continua viável:

- **Servidor + SSE:** `std::net::TcpListener` com uma thread por conexão. Um servidor estático HTTP/1.1 de desenvolvimento cabe em poucas centenas de linhas.
- **Watcher:** o crate `notify` (única dependência justificável) ou polling por `mtime` usando só a stdlib.
- **Injeção do `live.js`:** não precisa de `lol_html`. Basta procurar `</body>` nos bytes.
- **Lexer, splice, escrita atômica:** stdlib, partindo do `expand.rs` do `hashi-html`.

### 11.4 Novas decisões

| # | Decisão | Opções |
|---|---|---|
| **D1′** | Linguagem | ✅ **Rust** |
| **D2′** | Sintaxe | ✅ **As duas, num modelo único.** Toda diretiva é uma região. `<!-- @region id -->`…`<!-- @end id -->` é a forma neutra, sem verbo, para edição manual e por agentes. `<!-- copy nav from partials/nav.html -->`…`<!-- end nav -->` é uma região com verbo, mantida pelo `sync`. Lexer, validação, edição e live reload tratam as duas formas da mesma maneira |
| **D10** | Nome do repo e do binário | ✅ Repo renomeado para **`_hypermarkup`**. O nome do binário e do crate continua em aberto (`hypermarkup` ou `hm`) |
| **D11** | `set`/variáveis | ⏸️ Adiado. Será decidido depois, fora do MVP |
