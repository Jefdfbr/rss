#!/bin/bash

# Script de deploy para RSS API com SSL

set -e

echo "🚀 Iniciando deploy da RSS API..."

# Cores para output
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m' # No Color

# Verificar se docker está instalado
if ! command -v docker &> /dev/null; then
    echo -e "${RED}❌ Docker não está instalado!${NC}"
    exit 1
fi

if ! command -v docker-compose &> /dev/null; then
    echo -e "${RED}❌ Docker Compose não está instalado!${NC}"
    exit 1
fi

# Perguntar o email para Let's Encrypt
read -p "Digite seu email para Let's Encrypt: " EMAIL

if [ -z "$EMAIL" ]; then
    echo -e "${RED}❌ Email é obrigatório!${NC}"
    exit 1
fi

# Atualizar docker-compose.yml com o email
sed -i "s/seu-email@example.com/$EMAIL/g" docker-compose.yml

echo -e "${GREEN}✅ Email configurado${NC}"

# Verificar se já existe certificado
if [ -d "./ssl/live/desenvolvimento.alje.app" ] || docker volume inspect rss_certbot-etc &> /dev/null; then
    echo -e "${YELLOW}⚠️  Certificado SSL já existe. Pulando geração...${NC}"
    
    # Usar configuração com SSL
    if [ -f "nginx/conf.d/default-http-only.conf" ] && [ ! -f "nginx/conf.d/default-http-only.conf.bak" ]; then
        mv nginx/conf.d/default-http-only.conf nginx/conf.d/default-http-only.conf.bak
    fi
    
    if [ -f "nginx/conf.d/default.conf.ssl" ]; then
        mv nginx/conf.d/default.conf.ssl nginx/conf.d/default.conf
    fi
    
    echo -e "${GREEN}✅ Usando configuração SSL${NC}"
else
    echo -e "${YELLOW}📝 Configurando para obter certificado SSL...${NC}"
    
    # Usar configuração HTTP only primeiro
    if [ -f "nginx/conf.d/default.conf" ] && [ ! -f "nginx/conf.d/default.conf.ssl" ]; then
        cp nginx/conf.d/default.conf nginx/conf.d/default.conf.ssl
    fi
    
    if [ -f "nginx/conf.d/default-http-only.conf" ]; then
        cp nginx/conf.d/default-http-only.conf nginx/conf.d/default.conf
    fi
fi

# Build e iniciar containers
echo -e "${YELLOW}🔨 Building containers...${NC}"
docker-compose build

echo -e "${YELLOW}🚀 Iniciando containers...${NC}"
docker-compose up -d rss-api nginx

# Aguardar Nginx iniciar
echo -e "${YELLOW}⏳ Aguardando Nginx iniciar...${NC}"
sleep 5

# Verificar se certificado já existe
if [ ! -d "./ssl/live/desenvolvimento.alje.app" ]; then
    # Tentar obter certificado SSL
    echo -e "${YELLOW}🔒 Obtendo certificado SSL...${NC}"
    
    if docker-compose run --rm certbot; then
        echo -e "${GREEN}✅ Certificado SSL obtido com sucesso!${NC}"
        
        # Ativar configuração SSL
        echo -e "${YELLOW}🔧 Ativando configuração SSL...${NC}"
        
        if [ -f "nginx/conf.d/default.conf" ]; then
            mv nginx/conf.d/default.conf nginx/conf.d/default-http-only.conf.bak
        fi
        
        if [ -f "nginx/conf.d/default.conf.ssl" ]; then
            cp nginx/conf.d/default.conf.ssl nginx/conf.d/default.conf
        fi
        
        # Reiniciar Nginx
        docker-compose restart nginx
        
        echo -e "${GREEN}✅ SSL configurado e ativo!${NC}"
    else
        echo -e "${RED}❌ Falha ao obter certificado SSL${NC}"
        echo -e "${YELLOW}ℹ️  A API está rodando em HTTP. Verifique se:${NC}"
        echo "   - O domínio desenvolvimento.alje.app está apontando para este servidor"
        echo "   - As portas 80 e 443 estão abertas"
        echo ""
        echo "   Execute novamente este script após corrigir os problemas."
    fi
fi

echo ""
echo -e "${GREEN}✅ Deploy concluído!${NC}"
echo ""
echo "📋 Informações:"
echo "   - API rodando na porta 3000 (interna)"
echo "   - Nginx rodando nas portas 80 e 443"
echo "   - Domínio: desenvolvimento.alje.app"
echo ""
echo "🧪 Testar:"
echo "   HTTP:  curl 'http://desenvolvimento.alje.app/health'"
echo "   HTTPS: curl 'https://desenvolvimento.alje.app/health'"
echo ""
echo "📊 Ver logs:"
echo "   docker-compose logs -f"
echo ""
echo "🔄 Para renovar certificado SSL manualmente:"
echo "   docker-compose run --rm certbot renew"
echo "   docker-compose restart nginx"
