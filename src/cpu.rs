//! Uso de CPU a partir de dos lecturas de contadores acumulados.

/// Tiempos acumulados de una CPU (en las unidades del sistema: jiffies o 100 ns).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

/// Porcentaje de uso entre dos lecturas. `None` si no pasó tiempo o si los
/// contadores retrocedieron (suspensión, reinicio): nunca 0 falso, NaN ni negativo.
pub fn usage_pct(prev: CpuTimes, now: CpuTimes) -> Option<f32> {
    if now.total <= prev.total || now.busy < prev.busy {
        return None;
    }
    let d_total = (now.total - prev.total) as f64;
    let d_busy = (now.busy - prev.busy) as f64;
    Some((d_busy * 100.0 / d_total).clamp(0.0, 100.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_normal() {
        let a = CpuTimes {
            busy: 100,
            total: 1000,
        };
        let b = CpuTimes {
            busy: 150,
            total: 1200,
        };
        assert_eq!(usage_pct(a, b), Some(25.0));
    }

    #[test]
    fn usage_sin_tiempo_es_none() {
        let a = CpuTimes {
            busy: 100,
            total: 1000,
        };
        assert_eq!(usage_pct(a, a), None);
    }

    #[test]
    fn usage_contador_hacia_atras_es_none() {
        let a = CpuTimes {
            busy: 100,
            total: 1000,
        };
        assert_eq!(
            usage_pct(
                a,
                CpuTimes {
                    busy: 50,
                    total: 900
                }
            ),
            None
        );
        assert_eq!(
            usage_pct(
                a,
                CpuTimes {
                    busy: 90,
                    total: 1100
                }
            ),
            None
        );
    }

    #[test]
    fn usage_acotado_a_100() {
        let a = CpuTimes { busy: 0, total: 0 };
        assert_eq!(
            usage_pct(
                a,
                CpuTimes {
                    busy: 300,
                    total: 200
                }
            ),
            Some(100.0)
        );
    }
}
