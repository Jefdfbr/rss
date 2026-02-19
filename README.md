# RSS API - Rust Docker

API REST em Rust para processar feeds RSS, rodando em Docker com SSL.

## 📋 Funcionalidades

- **API REST** para buscar e processar feeds RSS
- **CORS habilitado** para requisições de qualquer origem
- **Docker** com build otimizado multi-stage
- **Nginx** como reverse proxy com SSL/TLS
- **Let's Encrypt** para certificados SSL gratuitos

## 🚀 Endpoints

### `GET /api/rss`

Busca e processa um feed RSS.

**Parâmetros:**
- `url` (obrigatório): URL do feed RSS
- `count` (opcional, padrão: 10): Quantidade de itens a retornar

**Exemplo:**
```
https://desenvolvimento.alje.app/api/rss?url=https://cartilha.cert.br/rss/cartilha-rss.xml&count=3
```

**Resposta:**
```json
{
  "status": "success",
  "items": [
    {
      "title": "Título do item",
      "link": "https://exemplo.com/item",
      "description": "Descrição do item",
      "pub_date": "Mon, 01 Jan 2024 12:00:00 +0000"
    }
  ]
}
```

### `GET /health`

Verifica o status da API.

**Resposta:**
```json
{
  "status": "ok",
  "service": "RSS API",
  "version": "0.1.0"
}
```

## 🛠️ Instalação e Deploy

### Pré-requisitos

- Docker e Docker Compose instalados
- Domínio apontado para o servidor (desenvolvimento.alje.app)
- Porta 80 e 443 abertas no firewall

### Passo 1: Clone ou configure o projeto

```bash
cd /home/debian/projetos/rss
```

### Passo 2: Configure o email no docker-compose.yml

Edite o arquivo `docker-compose.yml` e altere o email na seção do certbot:

```yaml
command: certonly --webroot --webroot-path=/var/www/html --email SEU-EMAIL@example.com --agree-tos --no-eff-email -d desenvolvimento.alje.app
```

### Passo 3: Inicie com HTTP (primeira vez)

Para obter o certificado SSL, primeiro inicie com HTTP:

```bash
# Renomeie a configuração SSL
mv nginx/conf.d/default.conf nginx/conf.d/default.conf.ssl

# Use a configuração HTTP only
mv nginx/conf.d/default-http-only.conf nginx/conf.d/default.conf

# Inicie os containers
docker-compose up -d rss-api nginx
```

### Passo 4: Obtenha o certificado SSL

```bash
docker-compose run --rm certbot
```

### Passo 5: Ative o SSL

Se o certificado foi obtido com sucesso:

```bash
# Restaure a configuração SSL
mv nginx/conf.d/default.conf nginx/conf.d/default-http-only.conf.bak
mv nginx/conf.d/default.conf.ssl nginx/conf.d/default.conf

# Reinicie o Nginx
docker-compose restart nginx
```

### Passo 6: Configure renovação automática

Adicione ao crontab para renovar certificados automaticamente:

```bash
crontab -e
```

Adicione a linha:
```
0 0 * * * cd /home/debian/projetos/rss && docker-compose run --rm certbot renew && docker-compose restart nginx
```

## 🔧 Comandos Úteis

### Ver logs
```bash
# Todos os containers
docker-compose logs -f

# Apenas a API
docker-compose logs -f rss-api

# Apenas o Nginx
docker-compose logs -f nginx
```

### Reconstruir e reiniciar
```bash
docker-compose down
docker-compose up -d --build
```

### Parar todos os containers
```bash
docker-compose down
```

### Verificar status
```bash
docker-compose ps
```

## 🧪 Testando

### Teste local (HTTP)
```bash
curl "http://localhost/api/rss?url=https://cartilha.cert.br/rss/cartilha-rss.xml&count=3"
```

### Teste produção (HTTPS)
```bash
curl "https://desenvolvimento.alje.app/api/rss?url=https://cartilha.cert.br/rss/cartilha-rss.xml&count=3"
```

### Teste health check
```bash
curl https://desenvolvimento.alje.app/health
```

## 📝 Estrutura do Projeto

```
rss/
├── src/
│   └── main.rs          # Código principal da API em Rust
├── nginx/
│   ├── nginx.conf       # Configuração principal do Nginx
│   ├── conf.d/
│   │   ├── default.conf # Configuração com SSL
│   │   └── default-http-only.conf # Configuração HTTP apenas
│   └── html/            # Diretório para ACME challenge
├── Cargo.toml           # Dependências do Rust
├── Dockerfile           # Build multi-stage do Rust
├── docker-compose.yml   # Orquestração dos containers
└── README.md           # Este arquivo
```

## 🔒 Segurança

- TLS 1.2 e 1.3 habilitados
- Headers de segurança configurados
- CORS configurado
- Certificados Let's Encrypt com renovação automática
- Redirect automático de HTTP para HTTPS

## 🐛 Troubleshooting

### Problema: Certificado SSL não foi gerado

Verifique se:
- O domínio está apontando corretamente para o servidor
- As portas 80 e 443 estão abertas
- O Nginx está rodando e acessível na porta 80

```bash
# Verificar logs do certbot
docker-compose logs certbot

# Testar manualmente
docker-compose run --rm certbot certonly --webroot --webroot-path=/var/www/html --email seu-email@example.com --agree-tos --no-eff-email --dry-run -d desenvolvimento.alje.app
```

### Problema: API não responde

```bash
# Verificar se o container está rodando
docker-compose ps

# Ver logs da API
docker-compose logs rss-api

# Reiniciar a API
docker-compose restart rss-api
```

### Problema: Erro de CORS

O CORS está configurado tanto na aplicação Rust quanto no Nginx. Verifique os logs para mais detalhes.

## 📄 Licença

MIT
