'use strict';
{
  const perfis = [['Campanha principal', '#ff3d7f'], ['100%', '#00d9ff'], ['Teste de mods', '#ff9f1c']];
  const demo = document.querySelector('.link-demo');
  const picks = demo.querySelector('.picks');
  const escolher = (i) => {
    const [nome, cor] = perfis[i];
    [...picks.children].forEach((b, n) => b.setAttribute('aria-pressed', n === i));
    demo.style.setProperty('--c', cor);
    demo.style.setProperty('--y', 29 + i * 70);
    document.getElementById('alvo').textContent = `aponta pra ${nome}`;
  };
  perfis.forEach(([nome, cor], i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = nome;
    b.style.setProperty('--c', cor);
    b.addEventListener('click', () => escolher(i));
    picks.append(b);
  });
  escolher(0);
}
