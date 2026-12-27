//! Descobre o assunto de uma manchete pelas palavras e devolve um ícone em pixel art. Tudo local.

pub struct Topic { pub name: &'static str, pub color: u32, words: &'static str, pub art: &'static str }

/// Palavras terminadas em $ só valem inteiras; as outras valem como começo de palavra.
pub const TOPICS: [Topic; 15] = [
    Topic { name: "Policia", color: 0x3F6FC4, words: "polici pm$ pms$ prf$ pf$ preso presa prende prisao detid crime crimin homicid assassin assassinad tiro tiros balead esfaque trafic droga assalt roub furt suspeit agress carcere delegac desaparec sumico violenc feminicid armas golpe estupr morta$ morto$ mortas$ mortos$ morre morreu", art: "................\n.......##\n.....######\n..############\n..############\n..#####oo#####\n..#####oo#####\n..###oooooo###\n..####oooo####\n...###o##o###\n...##########\n....########\n.....######\n......####\n.......##" },
    Topic { name: "Transito", color: 0xC9793A, words: "acident colis colid capot atropel br- rodov estrada transit onibus moto$ motos$ motocicl carro carros veicul caminh aeroport terminal passageir voo", art: "................\n................\n................\n....########\n...##oo##oo##\n...#ooo##ooo#\n..##ooo##ooo##\n.##############\n.##############\n.#oo########oo#\n.##############\n.##############\n...##......##\n...##......##" },
    Topic { name: "Tempo", color: 0x3C8FB8, words: "chuva chuvas temporal tempestad calor alag enchent seca$ estiagem frio$ vento ventania clima$ raio$ raios$ inund temperatur onda$", art: "................\n......####\n.....######\n...#########\n..############\n.##############\n.##############\n..############\n................\n...#...#...#\n..##..##..##\n..#...#...#\n................\n....#...#...#\n...##..##..##\n...#...#...#" },
    Topic { name: "Saude", color: 0x2FA084, words: "saude hospital vacin dengue medic doenc upa$ ubs$ samu$ covid virus cirurg pacient cancer remedio enferm sus$ gripe", art: "................\n.....######\n.....######\n.....######\n.....######\n.##############\n.##############\n.######oo######\n.######oo######\n.##############\n.##############\n.....######\n.....######\n.....######\n.....######" },
    Topic { name: "Educacao", color: 0x7A62C9, words: "escola educa universi faculdade campus aluno estudant professor enem$ vestibular sisu$ curso cursos letivo aula aulas creche ensino", art: "................\n................\n.......##\n.....######\n...##########\n.##############\n...##########.#\n.....######...#\n...#...##..#..#\n...###....##..#\n...#########..#\n...#########.###\n....#######..###\n......###" },
    Topic { name: "Esporte", color: 0x4C9C46, words: "futebol campeonat time$ jogo jogos gol$ gols$ atleta copa$ estadio torcid serie$ autodromo stock natacao trein final$ vence venceu derrota empat corrida volei basquete brasileirao pernambucano$ goleir atacant tecnico$ libertadores rodada jogador", art: "................\n...##########\n.##############\n.#.##########.#\n.#.###oo#####.#\n.##.########.##\n..##.######.##\n......####\n.......##\n.......##\n.......##\n.....######\n....########\n....########" },
    Topic { name: "Politica", color: 0x6C7A94, words: "prefeit vereador camara deputad governador governo senad eleic eleit ministr lula$ bolsonaro lei$ projeto secretari partido stf$ president congresso politic candidat mandato cargo", art: "................\n.......##\n.....######\n...##########\n.##############\n.##############\n................\n...##..##..##\n...##..##..##\n...##..##..##\n...##..##..##\n...##..##..##\n................\n..############\n.##############" },
    Topic { name: "Economia", color: 0xB8932E, words: "econom milhao milhoes bilh recursos preco precos inflac imposto venda vendas comerc banco salario pix$ r$ dolar loja lojas supermercad mercado juros selic investi empresa negocio consumid bolsa$ ipva$ iptu$", art: ".....######\n...##########\n..#####oo#####\n.####oooooo####\n.###oo#oo######\n.###oo#oo######\n.####ooooo#####\n.#####ooooo####\n.######oo#oo###\n.######oo#oo###\n.####oooooo####\n..#####oo#####\n...##########\n.....######" },
    Topic { name: "Emprego", color: 0x9A6B45, words: "vaga vagas emprego concurso selecao selet inscric contrat agencia$ trabalh estagio aprovad pss$ curricul", art: "................\n................\n.....######\n.....#....#\n.##############\n.##############\n.##############\n.######oo######\n.oooooo##oooooo\n.######oo######\n.##############\n.##############\n.##############" },
    Topic { name: "Cultura", color: 0xC25592, words: "festa show natal$ natalin reveillon cultur music teatro cinema filme forro sao$joao museu artista cantor cantora carnaval espetacul festiva livro turism danca novela exposic ceia ingress famos ator$ atriz$", art: "................\n.....##########\n.....##########\n.....##......##\n.....##......##\n.....##......##\n.....##......##\n.....##......##\n.....##......##\n..#####...#####\n.######..######\n.######..######\n..####....####" },
    Topic { name: "Religiao", color: 0x8C7A5A, words: "missa missas diocese igreja padre paroqui bispo papa$ catolic evangel romaria procissao santuario", art: ".......##\n.....######\n.......##\n.......##\n......####\n.....######\n....########\n...####oo####\n...###oooo###\n.##############\n.##############\n.##oo##oo##oo##\n.##oo#oooo#oo##\n.#####oooo#####\n.#####oooo#####" },
    Topic { name: "Fogo", color: 0xD2552F, words: "incendi fogo bombeir queimad explos chamas$ fogueira", art: ".......#\n.......##\n......###\n......####.#\n.....#####.##\n....#########\n...##########\n...###o#######\n..###oo##o####\n..###ooo#oo###\n..##ooooooo###\n..##ooooooo##\n...##ooooo###\n....##ooo###\n......####" },
    Topic { name: "Natureza", color: 0x5B9440, words: "agricul agro$ agroneg rural ambient ambiental animal animais cachorr gato$ gatos$ planta arvore ceasa$ aliment safra produtor rio$ peixe fauna flora lixo recicl", art: "................\n..........####\n.......#######\n.....#########\n....######o###\n...######o####\n...#####o####\n...####o#####\n...###o#####\n...##o#####\n...#o####\n...o##\n..##\n.##" },
    Topic { name: "Tecnologia", color: 0x4A7FA0, words: "tecnolog internet celular aplicativ app$ inteligenc ia$ robo$ robos$ digital google$ whatsapp$ instagram$ computador satelite software hacker chip$", art: "................\n....########\n....###oo###\n....#oooooo#\n....#oooooo#\n....#oooooo#\n....#oooooo#\n....#oooooo#\n....#oooooo#\n....#oooooo#\n....#oooooo#\n....########\n....###oo###\n....########" },
    Topic { name: "Obras", color: 0xC58A2B, words: "obra obras constru paviment reforma asfalt abastec agua$ energia$ iluminac saneament ponte$ barragem adutora manutenc", art: "................\n.......##\n......####\n......####\n.....oooooo\n.....######\n....########\n....oooooooo\n...##########\n...##########\n..oooooooooooo\n..############\n.##############\n.##############" },
];
pub const PAPER: Topic = Topic { name: "Jornal", color: 0x5A6478, words: "", art: "................\n.############\n.#oooooooooo#\n.#oooooooooo#\n.############\n.#oooo#oooo####\n.#oooo######.##\n.#oooo#oooo#.##\n.#oooo######.##\n.############.##\n.#oooooooooo#.##\n.############.##\n.#ooooooo######\n.##############" };

fn plain(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' => 'a', 'é' | 'ê' => 'e', 'í' => 'i', 'ó' | 'ô' | 'õ' => 'o', 'ú' | 'ü' => 'u', 'ç' => 'c', c => c }).collect()
}

/// O assunto com mais palavras vence; no empate, o que aparece primeiro na manchete.
pub fn find(title: &str) -> &'static Topic {
    let t = plain(title);
    let words: Vec<&str> = t.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '$')).filter(|w| !w.is_empty()).collect();
    let mut best: Option<(usize, usize, &'static Topic)> = None;
    for q in &TOPICS {
        let hits: Vec<usize> = words.iter().enumerate().filter(|(_, w)| q.words.split(' ').any(|k| if k == "r$" { **w == k } else { match k.strip_suffix('$') { Some(k) => **w == k, None => w.starts_with(k) } })).map(|(i, _)| i).collect();
        let Some(&first) = hits.first() else { continue };
        // "prefeitura" aparece em quase tudo: no empate, o outro assunto diz mais
        let weak = |t: &Topic| t.name == "Politica";
        if best.is_none_or(|(n, f, b)| hits.len() > n || (hits.len() == n && !weak(q) && (first < f || weak(b)))) { best = Some((hits.len(), first, q)) }
    }
    best.map_or(&PAPER, |b| b.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assuntos() {
        for (s, n) in [("Homem é detido suspeito de agressão e cárcere privado", "Policia"), ("Temporal causa alagamentos e deixa ônibus com passageiros ilhado", "Tempo"), ("Diocese divulga horários das missas de Natal", "Religiao"),
            ("Agência do Trabalho oferta 88 vagas", "Emprego"), ("Prefeitura registra mais de R$ 58 milhões em recursos captados", "Economia"), ("Time inicia venda de ingressos para estreia no campeonato", "Esporte"),
            ("Bombeiros combatem incêndio em prédio", "Fogo"), ("Cidade reforça ações contra a dengue", "Saude"), ("Algo sem pista nenhuma", "Jornal")] { assert_eq!(find(s).name, n, "{s}") }
        for t in TOPICS.iter().chain([&PAPER]) { assert!(t.art.lines().count() <= 16 && t.art.lines().all(|l| l.len() <= 16), "{}", t.name) }
    }
    /// Confere manchetes reais: MANCHETES=arquivo cargo test amostra -- --nocapture
    #[test]
    fn amostra() { if let Some(s) = std::env::var("MANCHETES").ok().and_then(|p| std::fs::read_to_string(p).ok()) { for l in s.lines() { println!("{:<11}{l}", find(l).name) } } }
}
