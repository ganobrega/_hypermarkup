# Etapa 2 — Prova de conceito de edição (M1)

Status: **implementada**. Ainda não há servidor nem live reload (Etapas 4 e 5).

## Objetivo

Ler um arquivo HTML, achar as regiões delimitadas por comentários, substituir uma delas e gravar no próprio arquivo, sem alterar nenhum byte fora da região.

## Decisões

| Decisão | Escolha |
|---|---|
| Linguagem | Rust, edição 2024, **sem dependências** (só a stdlib, como o hashi v1) |
| Binário | `hypermarkup` |
| Representação | O arquivo é sempre `&[u8]`. Nada é decodificado ou re-serializado |
| Achar comentários | Lexer próprio (`src/scan.rs`), não um parser DOM |
| Marcadores | `@region ID`/`@end ID`, `@region:ID:start`/`:end` e `copy ID from PATH`/`end ID`. Todos são regiões |
| Identidade da região | sha256 do conteúdo interno. `--expect` aceita 8+ dígitos hex |
| Escrita | Temporário na mesma pasta → `fsync` → `rename` → `fsync` da pasta |
| Interface para agentes | `--json` em todos os comandos, com erros tipados (`conflict`, `broken`, `not_found`…) |

## Alternativas consideradas

| Alternativa | Por que não |
|---|---|
| `html5ever` ou `lol_html` | Um parser DOM re-serializa o documento. O `lol_html` preservaria os bytes, mas traz dependências para um problema que se resolve com cerca de 250 linhas de lexer |
| Busca textual simples, como no `hashi-html` | Tomaria marcadores dentro de `<script>` e de atributos por regiões de verdade |
| `--expect` com o hash do arquivo inteiro | Qualquer edição em outra parte do arquivo geraria um conflito falso. O hash da região é mais preciso |
| `end ID` sempre ser marcador | `<!-- end of header -->` viraria um erro. Por isso o `end` sem `@` só conta quando fecha uma região aberta |

## Estrutura

```
src/scan.rs     lexer: comentários reais como offsets; raw text, atributos, svg/math, CDATA
src/region.rs   marcadores → regiões; aninhamento, cruzamento, duplicatas, não fechadas
src/edit.rs     splice, checagem de invariância, --expect, pós-validação, escrita atômica
src/lines.rs    linha:coluna e diff unificado (para humanos)
src/json.rs     escape de JSON
src/sha256.rs   SHA-256 (vindo do hashi-vendors)
src/main.rs     CLI: regions, get, set, check
```

## Critérios de aceitação

| Critério | Resultado |
|---|---|
| Os bytes fora da região ficam idênticos | ✅ Verificado em runtime (`assert`) e por 5.000 documentos aleatórios com BOM, CRLF, Latin-1 e iscas de marcador |
| Marcadores dentro de `<script>`, `<style>`, `<textarea>`, `<title>` e atributos são ignorados | ✅ |
| Problemas de estrutura são detectados com linha e coluna | ✅ Região não fechada, `@end` órfão, id duplicado, regiões cruzadas, marcador malformado, comentário e `<script>` não fechados |
| Conteúdo novo que quebraria o arquivo é recusado sem gravar nada | ✅ |
| Leitura desatualizada é detectada (`--expect`) | ✅ |
| `--dry-run` mostra o diff e não grava | ✅ |
| O site real passa em `check` | ✅ `ganobrega.github.io`: 10 arquivos, 0 problemas, 9 ms |
| Edição real no site | ✅ Numa cópia: `diff` de uma única linha |

O fuzz contínuo de 5 minutos previsto na Etapa 1 foi trocado por testes de propriedade determinísticos dentro do `cargo test` (20.000 entradas aleatórias no lexer). Assim eles não precisam de nightly nem do `cargo-fuzz`.

## Testes

`cargo test`: 28 testes de unidade, 8 testes de ponta a ponta do binário (`tests/cli.rs`) e 2 de propriedade (`tests/properties.rs`). O `cargo clippy -- -D warnings` passa sem avisos.

## Riscos conhecidos

- **Corrida entre ler e renomear:** o arquivo é relido antes do `rename`, mas sobra uma janela de microssegundos entre essa releitura e o `rename`. Fechá-la exigiria lock de arquivo, que nem todos os editores respeitam.
- **Conteúdo não UTF-8 no `--json`:** o `get --json` converte com perda (`U+FFFD`). O `get` sem `--json` devolve os bytes exatos.
- **Pasta `partials/` ignorada na busca** (herdado do v1): as fontes de `copy` ficam lá. Rever quando o `sync` existir.
- **Sem journal nem `undo` ainda:** Git e `--dry-run` cobrem por enquanto.
- **`copy` ainda não sincroniza:** a região é reconhecida (verbo e caminho), mas o comando `sync` é da Etapa 5/M5.

## Próximo passo

Etapa 3 (Web Components: header, footer e nav no padrão Light DOM, mais um widget em Shadow DOM) ou Etapa 4 (servidor de desenvolvimento). A escolha fica com o usuário.
