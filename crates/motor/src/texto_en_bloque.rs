/// Muchos textos cortos guardados uno tras otro en un solo bloque: una
/// asignación en vez de millones, y recorridos amables con la caché.
#[derive(Debug, Default)]
pub(crate) struct TextoEnBloque {
    texto: String,
    /// Inicio de cada texto; el último elemento marca el final del bloque.
    inicios: Vec<u32>,
}

impl TextoEnBloque {
    pub fn con_capacidad(textos: usize, bytes: usize) -> Self {
        let mut inicios = Vec::with_capacity(textos + 1);
        inicios.push(0);
        Self { texto: String::with_capacity(bytes), inicios }
    }

    pub fn agregar(&mut self, valor: &str) -> u32 {
        if self.inicios.is_empty() {
            self.inicios.push(0);
        }
        self.texto.push_str(valor);
        self.inicios.push(self.texto.len() as u32);
        (self.inicios.len() - 2) as u32
    }

    pub fn obtener(&self, posicion: u32) -> &str {
        let i = posicion as usize;
        &self.texto[self.inicios[i] as usize..self.inicios[i + 1] as usize]
    }

    /// Bytes de texto guardados (sin contar lo reservado de más).
    pub fn largo(&self) -> usize {
        self.texto.len()
    }

    /// Suelta lo reservado de más.
    pub fn ajustar(&mut self) {
        self.texto.shrink_to_fit();
        self.inicios.shrink_to_fit();
    }

    pub fn bytes(&self) -> usize {
        self.texto.capacity() + self.inicios.capacity() * size_of::<u32>()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guarda_y_devuelve_en_orden() {
        let mut bloque = TextoEnBloque::default();
        assert_eq!(bloque.agregar("hola"), 0);
        assert_eq!(bloque.agregar(""), 1);
        assert_eq!(bloque.agregar("año"), 2);
        assert_eq!(bloque.obtener(0), "hola");
        assert_eq!(bloque.obtener(1), "");
        assert_eq!(bloque.obtener(2), "año");
    }
}
