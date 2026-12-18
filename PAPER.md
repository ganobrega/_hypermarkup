# _hypermarkup — HTML nativo para pessoas e agentes de IA

> Write HTML. Keep HTML. Ship HTML.

**Documento de proposta · Etapa 2**

## Resumo

O _hypermarkup parte de uma regra simples. O arquivo que uma pessoa edita é o mesmo que o navegador recebe. Comentários HTML identificam trechos que ferramentas e agentes podem consultar e substituir. A página permanece publicável mesmo que a equipe deixe de usar o motor.

A prioridade proposta é garantir que toda edição bem-sucedida possa ser lida de volta exatamente como foi solicitada. Essa garantia dá suporte a três usos futuros do mesmo mecanismo de edição — sincronizar conteúdo entre páginas, inspecionar regiões no navegador e delegar alterações a agentes de IA.

## 1. O problema

Considere um site com 50 páginas e um cabeçalho compartilhado. Uma mudança no menu exige localizar as cópias, distinguir exceções locais e revisar o resultado. Uma pessoa também pode querer delegar a alteração de um título sem dar ao agente a tarefa de reescrever uma página inteira.

Nos dois casos, a ferramenta precisa saber onde começa e termina o conteúdo sob sua responsabilidade. O próprio documento pode declarar esses limites.

```html
<!-- copy header from partials/header.html -->
<header><a href="/">Home</a></header>
<!-- end header -->

<!-- @region hero -->
<section>
  <h1>Build with native HTML</h1>
</section>
<!-- @end hero -->
```

O cabeçalho já está disponível para o navegador. A diretiva registra a origem para uma futura sincronização. A região `hero` pode ser editada independentemente pelo identificador `index.html#hero`.

## 2. O que existe hoje

O núcleo em Rust usa apenas a biblioteca padrão. O lexer localiza comentários por posição em bytes. O analisador associa os marcadores, aceita regiões aninhadas e rejeita cruzamentos e identificadores duplicados no mesmo arquivo. O editor substitui um intervalo de bytes, verifica o exterior da região e analisa o resultado antes da gravação atômica.

A CLI da Etapa 2 já permite descobrir, ler, pré-visualizar e validar regiões. Para uma página como a do exemplo, o fluxo começa assim.

```sh
hypermarkup regions index.html --json
hypermarkup get index.html#hero --json
printf '%s' '<section><h1>Welcome</h1></section>' |
  hypermarkup set index.html#hero --dry-run
hypermarkup check index.html
```

O modo `--dry-run` mostra a alteração sem gravá-la. Para aplicar uma edição baseada em uma leitura anterior, o cliente pode fornecer a `--expect` o SHA-256 retornado por `get`. Para conteúdo fora de UTF-8, a saída simples de `get` preserva os bytes. O campo textual do JSON pode perder informação.

As seções seguintes descrevem propostas. Os comandos adicionais e as subdivisões do roteiro ainda dependem de aprovação.

## 3. Confiabilidade antes de novas operações

### Garantir que a leitura confirme a escrita

Na Etapa 2, uma substituição pode preservar todos os bytes externos e ainda alterar o limite lógico da região. O caso abaixo foi reproduzido com o comando `set`.

| Passo | Conteúdo |
|---|---|
| Arquivo inicial | `<!-- copy nav from nav.html -->old<!-- end nav -->` |
| Conteúdo solicitado | `A<!-- end nav -->B` |
| Arquivo após a gravação | `<!-- copy nav from nav.html -->A<!-- end nav -->B<!-- end nav -->` |
| Resultado de `get` | `A` |

O primeiro fechamento encerra a região. O segundo passa a ser tratado como comentário comum. A análise estrutural aceita o arquivo e o hash anunciado pela escrita diverge daquele obtido na leitura seguinte.

A correção proposta é verificar, após a nova análise, se o início da região continua no mesmo byte, se o fim corresponde ao início mais o tamanho do conteúdo enviado e se o intervalo contém exatamente os bytes solicitados. Qualquer divergência deve cancelar a gravação.

O teste de regressão deve confirmar que esse caso deixa o arquivo intacto. Os testes de propriedade devem verificar, em toda operação aceita, a igualdade entre os bytes enviados e os recuperados, a igualdade dos hashes e a preservação do prefixo e do sufixo externos.

### Reduzir conflitos de gravação

A releitura atual ocorre antes de preparar e sincronizar o temporário. Repetir a verificação imediatamente antes da renomeação reduz a janela de concorrência. Ainda pode ocorrer uma alteração entre a última leitura e a renomeação. A limpeza em caso de erro deve remover apenas o temporário criado pela própria operação.

### Tornar os resultados previsíveis para automação

Padronizar falhas de uso, leitura, validação e escrita quando o cliente solicitar `--json`. Por exemplo, uma chamada de `get` sem identificador deveria retornar uma resposta como esta.

```json
{"ok":false,"error":"usage","message":"expected exactly one FILE#ID"}
```

Preservar os códigos de saída atuais — 0 para sucesso, 1 para problema ou conflito e 2 para erro de uso ou de entrada e saída. Testar a resposta e o código em conjunto.

Automatizar no GitHub Actions a execução de `cargo test`, `cargo clippy --all-targets -- -D warnings` e `cargo fmt --check`. Medir o tempo de análise e edição em arquivos de diferentes tamanhos e em sites com muitas páginas antes de definir metas de desempenho.

## 4. Trabalhar com sites existentes

Uma equipe deve conseguir adotar o motor aos poucos. Os comandos propostos abaixo cobrem desde a descoberta da estrutura até a remoção de marcadores.

| Comando proposto | Resultado esperado |
|---|---|
| `hypermarkup tree index.html` | Mostrar a hierarquia das regiões e indicar as diretivas `copy`. |
| `hypermarkup inspect index.html#hero` | Exibir posição, tamanho em bytes, região pai, filhos e SHA-256. |
| `hypermarkup wrap index.html#hero --lines 24:48` | Inserir marcadores em torno de um trecho existente, preservando o conteúdo. |
| `hypermarkup unwrap index.html#hero` | Remover somente os dois comentários delimitadores. |
| `hypermarkup doctor` | Diagnosticar referências ausentes, conflitos e problemas estruturais no projeto. |

Um critério de aceitação para `wrap` e `unwrap` é que a sequência das duas operações, sem edições intermediárias, recupere o arquivo original byte por byte. A ferramenta deve recusar limites que produzam marcadores invisíveis ao lexer ou regiões cruzadas.

## 5. Componentes e desenvolvimento local

### Web Components

Usar Light DOM para cabeçalhos, navegação e rodapés, mantendo o conteúdo editorial acessível no documento. Reservar Shadow DOM para widgets que precisem de isolamento. Antes de criar um componente, verificar quanto do comportamento o navegador já oferece.

```html
<hm-accordion>
  <details>
    <summary>What is _hypermarkup?</summary>
    <p>A native HTML engine.</p>
  </details>
</hm-accordion>
```

Neste exemplo, o conteúdo pode ser aberto e fechado mesmo sem carregar o componente. O JavaScript só se justifica se acrescentar um comportamento útil. A distribuição do conteúdo compartilhado entre páginas fica a cargo de `sync`.

### Servidor e recarregamento

O comando proposto `hypermarkup dev` deve servir a pasta atual com configuração inicial zero. Na etapa de live reload, o navegador receberia avisos por SSE quando os arquivos mudassem. O código auxiliar seria entregue apenas nas respostas de desenvolvimento. Os arquivos publicados permaneceriam intactos.

### Inspetor visual

Com `hypermarkup dev --inspect`, o navegador poderia destacar regiões e mostrar a relação entre a página e o código-fonte.

```text
┌─ header · copy ─────────────────────────┐
│ Home                                    │
└─────────────────────────────────────────┘
┌─ hero ──────────────────────────────────┐
│ Build with native HTML                  │
└─────────────────────────────────────────┘
```

Ao selecionar uma região, a pessoa poderia copiar a referência, consultar arquivo e linhas, abrir o editor, navegar pelas regiões aninhadas e localizar a origem de uma cópia.

Uma região pode abranger vários elementos, texto solto ou nenhum conteúdo visível. O inspetor precisa oferecer também uma lista navegável e respeitar os limites identificados no arquivo ao abrir o editor.

## 6. Sincronização de conteúdo compartilhado

A proposta para `hypermarkup sync` é atualizar os intervalos marcados com `copy` diretamente nas páginas. A fonte define o conteúdo compartilhado. Cada página contém HTML completo e pode ser publicada separadamente.

| Modo proposto | Uso |
|---|---|
| `sync --dry-run` | Revisar as diferenças antes de aplicar as mudanças. |
| `sync --check` | Detectar divergências em integração contínua sem gravar arquivos. |
| `sync` | Aplicar as alterações validadas e informar o resultado por arquivo. |

Antes da primeira gravação, resolver as referências, detectar ciclos e arquivos ausentes, calcular as substituições e validar todos os resultados. No modo incremental, reavaliar apenas as páginas afetadas pela alteração de uma fonte.

**Decisão em aberto — alterações manuais.** Comparar a fonte atual com a cópia atual revela uma diferença, mas não informa qual lado mudou. Para detectar conflitos com precisão, é preciso definir como registrar a última sincronização, por exemplo com um hash. Até essa decisão, a ferramenta deve expor as divergências para revisão antes de sobrescrever conteúdo de origem incerta.

**Limite da garantia — múltiplos arquivos.** A renomeação atômica protege cada arquivo individualmente. Uma falha de disco durante a atualização de 50 páginas ainda pode deixar parte delas atualizada. O relatório deve identificar as gravações concluídas, as pendentes e a falha encontrada, permitindo retomar a operação.

## 7. Integração com agentes de IA

Uma descrição opcional no marcador pode ajudar o agente a escolher uma região sem ler a página inteira.

```html
<!-- @region hero description="Homepage introduction" -->
<section><h1>Welcome</h1></section>
<!-- @end hero -->
```

A interpretação estruturada de `description` é uma extensão proposta. O atributo descreve a finalidade do trecho e não participa da renderização.

A integração MCP deve reutilizar as mesmas operações e garantias da CLI.

| Ferramenta proposta | Responsabilidade |
|---|---|
| `list_regions` | Descobrir regiões disponíveis. |
| `inspect_region` | Consultar metadados e relações de aninhamento. |
| `get_region` | Ler conteúdo e hash. |
| `preview_edit` | Mostrar a diferença prevista. |
| `set_region` | Aplicar a substituição com verificação do hash esperado. |
| `check_project` | Validar marcadores e relatar problemas. |
| `sync_regions` | Atualizar regiões compartilhadas. |

Para alterar o título da página inicial, o agente localiza `hero`, lê seu conteúdo e hash, prepara a mudança e consulta a prévia. Na gravação, envia o hash da leitura. Se outra pessoa editou a região nesse intervalo, o agente recebe um conflito e precisa reler o trecho antes de decidir como prosseguir.

## 8. Distribuição e limites do projeto

Disponibilizar binários pré-compilados para Linux, macOS e Windows. Manter `hypermarkup` como nome oficial e avaliar `hm` como alias opcional.

A pergunta para avaliar cada proposta é **“isso cria uma segunda representação do HTML?”**. Se a funcionalidade exigir manter outra versão da página para publicação, ela fica fora do projeto.

Esse critério exclui templates, JSX, variáveis e condicionais de compilação, conversão de Markdown em HTML e diretórios de saída. Também se propõe evitar Virtual DOM, bundler, banco de dados ou configuração obrigatórios e um framework CSS próprio. A página deve continuar utilizável quando a ferramenta for removida.

## 9. Roteiro proposto

| Etapa | Entrega | Critério para avaliar o resultado |
|---|---|---|
| 2.1 | Integridade, concorrência, JSON e testes | Toda escrita aceita pode ser confirmada por leitura. Falhas têm respostas previsíveis. |
| 2.2 | `tree`, `inspect`, `wrap` e `unwrap` | Uma página existente pode receber e perder marcadores sem alteração dos demais bytes. |
| 3 | Web Components | O conteúdo essencial permanece acessível com JavaScript desativado. |
| 4 | Servidor local | Uma pasta de HTML pode ser servida com um comando. |
| 5 | Sincronização e live reload | Alterações compartilhadas podem ser revisadas, aplicadas e vistas no navegador. |
| 5.1 | Inspetor visual | Uma seleção na página leva à região correta do arquivo. |
| 6 | MCP | Um agente consegue realizar uma edição delimitada e detectar uma leitura desatualizada. |
| 7 | Estabilização e distribuição | Desempenho medido e binários testados nas plataformas suportadas. |

A primeira entrega recomendada é um teste de regressão para o fechamento antecipado de `copy`, seguido da correção no editor. A mesma garantia servirá de base para a sincronização e para as edições feitas por agentes.
